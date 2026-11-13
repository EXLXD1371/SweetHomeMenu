//! Version 2 archives. Historical Python version 1 is intentionally unsupported.
use crate::{
    database::{Database, Error, Result},
    images,
    quantity::Quantity,
    service::{business, snapshot, MenuService, Snapshot},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, Transaction};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};
use tempfile::{NamedTempFile, TempDir};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

const MAX_TOTAL: u64 = 512 * 1024 * 1024;
const MAX_MANIFEST: u64 = 16 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: String,
    version: u32,
    data: Snapshot,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupPreview {
    pub token: String,
    pub dishes: usize,
    pub ingredients: usize,
    pub categories: usize,
    pub images: usize,
}
pub struct PreparedBackup {
    data: Snapshot,
    stage: TempDir,
    preview: BackupPreview,
}
impl PreparedBackup {
    pub fn preview(&self) -> &BackupPreview {
        &self.preview
    }
}
fn invalid(e: impl std::fmt::Display) -> Error {
    business("invalid_backup", format!("备份无效：{e}"))
}
fn references(data: &Snapshot) -> BTreeSet<String> {
    data.dishes
        .iter()
        .filter_map(|d| d.image.clone())
        .chain(data.ingredients.iter().filter_map(|i| i.image.clone()))
        .collect()
}
fn read_bounded(reader: impl Read, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = vec![];
    reader.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(invalid("内容超过大小上限"));
    }
    Ok(bytes)
}
fn image_data(bytes: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(bytes))
}

pub fn prepare(path: &Path) -> Result<PreparedBackup> {
    if fs::metadata(path)?.len() > MAX_TOTAL {
        return Err(invalid("归档超过 512 MB"));
    }
    let mut zip = ZipArchive::new(File::open(path)?).map_err(invalid)?;
    let mut total = 0_u64;
    let mut names = BTreeSet::new();
    for index in 0..zip.len() {
        let entry = zip.by_index(index).map_err(invalid)?;
        total = total
            .checked_add(entry.size())
            .ok_or_else(|| invalid("大小溢出"))?;
        if total > MAX_TOTAL || !names.insert(entry.name().to_owned()) {
            return Err(invalid("内容过大或存在重名文件"));
        }
        if entry.name() != "manifest.json" && !images::valid_reference(entry.name()) {
            return Err(invalid("存在非法文件路径"));
        }
    }
    let manifest_bytes =
        read_bounded(zip.by_name("manifest.json").map_err(invalid)?, MAX_MANIFEST)?;
    let manifest: Manifest = serde_json::from_slice(&manifest_bytes).map_err(invalid)?;
    if manifest.format != "SweetHomeMenu" || manifest.version != 2 {
        return Err(invalid("仅支持新版格式 2，不导入历史原型备份"));
    }
    let refs = references(&manifest.data);
    let expected: BTreeSet<_> = std::iter::once("manifest.json".to_owned())
        .chain(refs.iter().cloned())
        .collect();
    if names != expected {
        return Err(invalid("图片缺失或包含未引用文件"));
    }
    let stage = tempfile::tempdir()?;
    // Validate all fields and references against the actual schema, in isolation.
    let mut validation = Database::open(stage.path())?;
    for id in manifest
        .data
        .dishes
        .iter()
        .map(|d| d.id)
        .chain(manifest.data.ingredients.iter().map(|i| i.id))
        .chain(manifest.data.categories.iter().map(|c| c.id))
    {
        if !(1..=9_007_199_254_740_991).contains(&id) {
            return Err(invalid("ID 超出有效整数范围"));
        }
    }
    validation
        .write(|tx| replace(tx, &manifest.data))
        .map_err(invalid)?;
    // Snapshot round-trip catches non-canonical decimal strings without losing precision.
    let data = snapshot(&validation.connection)?;
    drop(validation);
    let mut actual_total = manifest_bytes.len() as u64;
    for reference in &refs {
        let bytes = read_bounded(
            zip.by_name(reference).map_err(invalid)?,
            images::MAX_IMAGE as u64,
        )?;
        actual_total += bytes.len() as u64;
        if actual_total > MAX_TOTAL {
            return Err(invalid("实际解压内容超过 512 MB"));
        }
        let stored = images::store(stage.path(), Some(&image_data(&bytes))).map_err(invalid)?;
        if stored.as_deref() != Some(reference) {
            return Err(invalid("图片名称与摘要或格式不符"));
        }
    }
    let token = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&data).map_err(invalid)?)
    );
    let preview = BackupPreview {
        token,
        dishes: data.dishes.len(),
        ingredients: data.ingredients.len(),
        categories: data.categories.len(),
        images: refs.len(),
    };
    Ok(PreparedBackup {
        data,
        stage,
        preview,
    })
}

fn write_archive(data: &Snapshot, root: &Path, destination: &Path) -> Result<()> {
    if !destination
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("shmenu"))
    {
        return Err(business("validation", "备份文件扩展名必须为 .shmenu"));
    }
    let bytes = serde_json::to_vec(&Manifest {
        format: "SweetHomeMenu".into(),
        version: 2,
        data: data.clone(),
    })
    .map_err(invalid)?;
    if bytes.len() as u64 > MAX_MANIFEST {
        return Err(invalid("数据清单超过 16 MB"));
    }
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = NamedTempFile::new_in(parent)?;
    {
        let mut zip = ZipWriter::new(temp.as_file_mut());
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zip.start_file("manifest.json", options).map_err(invalid)?;
        zip.write_all(&bytes)?;
        let mut total = bytes.len() as u64;
        for reference in references(data) {
            if !images::valid_reference(&reference) {
                return Err(invalid("图片路径无效"));
            }
            let bytes = read_bounded(File::open(root.join(&reference))?, images::MAX_IMAGE as u64)?;
            let (hash, _) = reference
                .strip_prefix("images/")
                .unwrap()
                .split_once('.')
                .unwrap();
            if format!("{:x}", Sha256::digest(&bytes)) != hash {
                return Err(invalid("图片内容已损坏"));
            }
            total += bytes.len() as u64;
            if total > MAX_TOTAL {
                return Err(invalid("备份内容超过 512 MB"));
            }
            zip.start_file(reference, options).map_err(invalid)?;
            zip.write_all(&bytes)?;
        }
        zip.finish().map_err(invalid)?;
    }
    if temp.as_file().metadata()?.len() > MAX_TOTAL {
        return Err(invalid("归档超过 512 MB"));
    }
    temp.as_file().sync_all()?;
    temp.persist(destination).map_err(|e| Error::Io(e.error))?;
    Ok(())
}

fn replace(tx: &Transaction<'_>, data: &Snapshot) -> Result<()> {
    tx.execute_batch("DELETE FROM dishes; DELETE FROM ingredients; DELETE FROM categories;")?;
    for c in &data.categories {
        tx.execute(
            "INSERT INTO categories(id,name) VALUES (?1,?2)",
            params![c.id, c.name],
        )?;
    }
    for i in &data.ingredients {
        tx.execute(
            "INSERT INTO ingredients(id,name,unit,image_ref,note) VALUES (?1,?2,?3,?4,?5)",
            params![i.id, i.name, i.unit, i.image, i.note],
        )?;
        for alias in &i.aliases {
            tx.execute(
                "INSERT INTO ingredient_aliases(ingredient_id,name) VALUES (?1,?2)",
                params![i.id, alias],
            )?;
        }
    }
    for d in &data.dishes {
        tx.execute("INSERT INTO dishes(id,name,image_ref,cooking_difficulty,preparation_difficulty,estimated_minutes,category_id) VALUES (?1,?2,?3,?4,?5,?6,?7)",params![d.id,d.name,d.image,d.cooking,d.preparation,d.minutes,d.category_id])?;
    }
    for r in &data.dish_ingredients {
        let amount = r
            .quantity
            .as_ref()
            .map(|q| q.parse::<Quantity>().map(Quantity::scaled).map_err(invalid))
            .transpose()?;
        tx.execute(
            "INSERT INTO dish_ingredients VALUES (?1,?2,?3,?4,?5)",
            params![r.dish_id, r.ingredient_id, amount, r.note, r.optional],
        )?;
    }
    Ok(())
}

impl MenuService {
    pub fn export_backup(&mut self, path: &Path) -> Result<()> {
        let root = self.db.path().parent().unwrap().to_path_buf();
        self.db
            .write(|tx| write_archive(&snapshot(tx)?, &root, path))
    }
    pub fn restore_backup(&mut self, prepared: &PreparedBackup, token: &str) -> Result<String> {
        if token != prepared.preview.token {
            return Err(business("stale_preview", "请重新选择并预览备份"));
        }
        let root = self.db.path().parent().unwrap().to_path_buf();
        let recovery_dir = root.join("recovery");
        fs::create_dir_all(&recovery_dir)?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(invalid)?
            .as_nanos();
        let recovery = recovery_dir.join(format!("before-restore-{stamp}.shmenu"));
        self.db.write(|tx| {
            // Must succeed before replacing any live data. Keep old image files until commit.
            write_archive(&snapshot(tx)?, &root, &recovery)?;
            for reference in references(&prepared.data) {
                let bytes = fs::read(prepared.stage.path().join(&reference))?;
                let actual = images::store(&root, Some(&image_data(&bytes)))?;
                if actual.as_deref() != Some(&reference) {
                    return Err(invalid("图片引用校验失败"));
                }
            }
            replace(tx, &prepared.data)
        })?;
        Ok(recovery.to_string_lossy().into_owned())
    }
}

#[cfg(test)]
mod tests;
