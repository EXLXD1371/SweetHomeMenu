//! Version 2 archives. Historical Python version 1 is intentionally unsupported.
use crate::{
    database::{Database, Error, Result},
    images,
    quantity::Quantity,
    service::{business, snapshot, MenuService, Snapshot},
};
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

// Keep full-resolution catalog art; processing remains bounded to one image.
const MAX_TOTAL: u64 = 4 * 1024 * 1024 * 1024;
const MAX_MANIFEST: u64 = 16 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: String,
    version: u32,
    #[serde(default, rename = "dataVersion")]
    data_version: u32,
    data: Snapshot,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupPreview {
    pub token: String,
    pub dishes: usize,
    pub ingredients: usize,
    pub categories: usize,
    pub dish_groups: usize,
    pub ingredient_groups: usize,
    pub meal_records: usize,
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
fn checked_total(total: u64, size: u64) -> Result<u64> {
    let total = total.checked_add(size).ok_or_else(|| invalid("大小溢出"))?;
    if total > MAX_TOTAL {
        return Err(invalid("归档或解压内容超过 4 GiB"));
    }
    Ok(total)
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
fn upgrade_legacy(data: &mut Snapshot) {
    use crate::service::{Category, Group};
    data.dish_groups = data
        .categories
        .iter()
        .map(|c| Group {
            id: c.id,
            name: c.name.clone(),
            position: c.id,
            fruit_default: c.name == "水果",
        })
        .collect();
    for d in &mut data.dishes {
        d.fruit = data
            .dish_groups
            .iter()
            .any(|g| Some(g.id) == d.category_id && g.fruit_default);
    }
    for c in &mut data.categories {
        c.group_id = c.id;
        c.position = 0;
        if c.name != "水果" {
            c.name = "未细分".into();
        }
    }
    let mut next_id = data.categories.iter().map(|c| c.id).max().unwrap_or(0) + 1;
    for (name, children) in [
        (
            "荤菜",
            &["禽类", "猪肉类", "牛肉类", "羊肉类", "海鲜类", "综合荤菜"][..],
        ),
        ("素菜", &["叶菜类", "根茎类", "菌菇类", "豆制品类"][..]),
        ("汤", &["肉汤", "蔬菜汤", "海鲜汤"][..]),
        ("主食", &["米饭类", "面食类", "粥类"][..]),
    ] {
        if let Some(g) = data.dish_groups.iter().find(|g| g.name == name) {
            for (position, name) in children.iter().enumerate() {
                data.categories.push(Category {
                    id: next_id,
                    name: (*name).into(),
                    group_id: g.id,
                    position: position as i64 + 1,
                });
                next_id += 1;
            }
        }
    }
    data.ingredient_groups = ["蔬菜", "肉禽", "水产", "蛋奶", "粮油", "调味品", "水果"]
        .iter()
        .enumerate()
        .map(|(n, name)| Group {
            id: n as i64 + 1,
            name: (*name).into(),
            position: n as i64,
            fruit_default: false,
        })
        .collect();
}

pub fn prepare(path: &Path) -> Result<PreparedBackup> {
    checked_total(0, fs::metadata(path)?.len())?;
    let mut zip = ZipArchive::new(File::open(path)?).map_err(invalid)?;
    let mut total = 0_u64;
    let mut names = BTreeSet::new();
    for index in 0..zip.len() {
        let entry = zip.by_index(index).map_err(invalid)?;
        total = checked_total(total, entry.size())?;
        if !names.insert(entry.name().to_owned()) {
            return Err(invalid("存在重名文件"));
        }
        if entry.name() != "manifest.json" && !images::valid_reference(entry.name()) {
            return Err(invalid("存在非法文件路径"));
        }
    }
    let manifest_bytes =
        read_bounded(zip.by_name("manifest.json").map_err(invalid)?, MAX_MANIFEST)?;
    let raw: serde_json::Value = serde_json::from_slice(&manifest_bytes).map_err(invalid)?;
    let mut manifest: Manifest = serde_json::from_value(raw.clone()).map_err(invalid)?;
    if manifest.format != "SweetHomeMenu" || manifest.version != 2 {
        return Err(invalid("仅支持新版格式 2，不导入历史原型备份"));
    }
    for id in manifest
        .data
        .categories
        .iter()
        .map(|c| c.id)
        .chain(manifest.data.ingredients.iter().map(|i| i.id))
        .chain(manifest.data.dishes.iter().map(|d| d.id))
    {
        if !(1..=9_007_199_254_740_991).contains(&id) {
            return Err(invalid("ID 超出有效整数范围"));
        }
    }
    if manifest.data_version > 2 {
        return Err(invalid("此备份包含更新的数据结构，请升级应用"));
    }
    if manifest.data_version < 2 && raw["data"].get("mealRecords").is_some() {
        return Err(invalid("用餐记录缺少数据版本 2 标记"));
    }
    if manifest.data_version == 2 && !raw["data"]["mealRecords"].is_array() {
        return Err(invalid("缺少用餐记录数据"));
    }
    if raw["data"]["mealRecords"].as_array().is_some_and(|rows| {
        rows.iter().any(|r| {
            ["id", "date", "dishId", "name", "position"]
                .iter()
                .any(|field| r.get(*field).is_none())
        })
    }) {
        return Err(invalid("用餐记录字段不完整"));
    }
    if manifest.data_version == 0 {
        if raw["data"].get("dishGroups").is_some()
            || raw["data"].get("ingredientGroups").is_some()
            || raw["data"]["categories"].as_array().is_some_and(|v| {
                v.iter()
                    .any(|c| c.get("groupId").is_some() || c.get("position").is_some())
            })
            || raw["data"]["ingredients"]
                .as_array()
                .is_some_and(|v| v.iter().any(|i| i.get("groupId").is_some()))
            || raw["data"]["dishes"]
                .as_array()
                .is_some_and(|v| v.iter().any(|d| d.get("fruit").is_some()))
        {
            return Err(invalid("扩展数据缺少数据版本标记"));
        }
        upgrade_legacy(&mut manifest.data);
    } else {
        for field in ["dishGroups", "ingredientGroups"] {
            if !raw["data"][field].is_array() {
                return Err(invalid("缺少分组数据"));
            }
        }
        for (collection, fields) in [
            ("categories", &["groupId", "position"][..]),
            ("ingredients", &["groupId"][..]),
            ("dishes", &["fruit"][..]),
            ("dishGroups", &["fruitDefault"][..]),
        ] {
            if raw["data"][collection].as_array().is_some_and(|items| {
                items
                    .iter()
                    .any(|item| fields.iter().any(|field| item.get(*field).is_none()))
            }) {
                return Err(invalid("缺少分组或录入方式字段"));
            }
        }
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
        .chain(manifest.data.dish_groups.iter().map(|g| g.id))
        .chain(manifest.data.ingredient_groups.iter().map(|g| g.id))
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
        actual_total = checked_total(actual_total, bytes.len() as u64)?;
        let stored = images::store_bytes(stage.path(), &bytes).map_err(invalid)?;
        if &stored != reference {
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
        dish_groups: data.dish_groups.len(),
        ingredient_groups: data.ingredient_groups.len(),
        meal_records: data.meal_records.len(),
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
        data_version: 2,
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
            total = checked_total(total, bytes.len() as u64)?;
            zip.start_file(reference, options).map_err(invalid)?;
            zip.write_all(&bytes)?;
        }
        zip.finish().map_err(invalid)?;
    }
    checked_total(0, temp.as_file().metadata()?.len())?;
    temp.as_file().sync_all()?;
    temp.persist(destination).map_err(|e| Error::Io(e.error))?;
    Ok(())
}

fn replace(tx: &Transaction<'_>, data: &Snapshot) -> Result<()> {
    // A previous backup may contain the former bundled PNGs.
    tx.execute(
        "DELETE FROM installed_catalogs WHERE name=?1",
        [crate::builtin::DETAIL_KEY],
    )?;
    // Restoring a chosen snapshot must not re-add removed preset recipes on the next start.
    tx.execute(
        "INSERT OR IGNORE INTO installed_catalogs(name) VALUES ('catalog-v1')",
        [],
    )?;
    tx.execute_batch("DELETE FROM meal_records; DELETE FROM dishes; DELETE FROM ingredients; DELETE FROM categories; DELETE FROM dish_groups; DELETE FROM ingredient_groups; DELETE FROM pending_examples;")?;
    for g in &data.dish_groups {
        tx.execute(
            "INSERT INTO dish_groups(id,name,position,fruit_default) VALUES (?1,?2,?3,?4)",
            params![g.id, g.name, g.position, g.fruit_default],
        )?;
    }
    for g in &data.ingredient_groups {
        if g.fruit_default {
            return Err(invalid("食材组不应包含水果录入标记"));
        }
        tx.execute(
            "INSERT INTO ingredient_groups(id,name,position) VALUES (?1,?2,?3)",
            params![g.id, g.name, g.position],
        )?;
    }
    for c in &data.categories {
        tx.execute(
            "INSERT INTO categories(id,name,group_id,position) VALUES (?1,?2,?3,?4)",
            params![c.id, c.name, c.group_id, c.position],
        )?;
    }
    for i in &data.ingredients {
        tx.execute(
            "INSERT INTO ingredients(id,name,unit,image_ref,note,group_id) VALUES (?1,?2,?3,?4,?5,?6)",
            params![i.id, i.name, i.unit, i.image, i.note, i.group_id],
        )?;
        for alias in &i.aliases {
            tx.execute(
                "INSERT INTO ingredient_aliases(ingredient_id,name) VALUES (?1,?2)",
                params![i.id, alias],
            )?;
        }
    }
    for d in &data.dishes {
        tx.execute("INSERT INTO dishes(id,name,image_ref,cooking_difficulty,preparation_difficulty,estimated_minutes,category_id,fruit) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",params![d.id,d.name,d.image,d.cooking,d.preparation,d.minutes,d.category_id,d.fruit])?;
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
    for r in &data.meal_records {
        tx.execute(
            "INSERT INTO meal_records(id,date,dish_id,name,position) VALUES (?1,?2,?3,?4,?5)",
            params![r.id, r.date, r.dish_id, r.name, r.position],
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
                let actual = images::store_bytes(&root, &bytes)?;
                if actual != reference {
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
