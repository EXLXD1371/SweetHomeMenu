//! Install the bundled catalog once, adding missing recipes without replacing user data.
use crate::{
    database::{Error, Result},
    images,
    quantity::Quantity,
    service::{business, MenuService},
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use std::{collections::BTreeMap, fs::File, io::Read, path::Path};
use zip::ZipArchive;

const CATALOG: &str = include_str!("../../content/catalog.json");
const GROUPS: &str = include_str!("../../content/catalog-groups.json");
const CATALOG_KEY: &str = "catalog-v1";
pub(crate) const DETAIL_KEY: &str = "detail-jpeg-v1";

/// Release packaging check. Refuses an existing directory, so saved menus cannot be overwritten.
pub fn verify_release(executable: &Path, directory: &Path) -> Result<()> {
    std::fs::create_dir(directory)?;
    let catalog: Catalog = serde_json::from_str(CATALOG).map_err(invalid)?;
    let mut service = MenuService::open(directory)?;
    let added = service.install_builtin_catalog(executable)?;
    let data = service.snapshot()?;
    if added != catalog.dishes.len() || data.dishes.len() != catalog.dishes.len() {
        return Err(invalid("未完整载入内置菜单"));
    }
    for dish in &data.dishes {
        let reference = dish.image.as_deref().ok_or_else(|| invalid("缺少图片"))?;
        service.read_image(reference)?;
        service.read_thumbnail(reference)?;
    }
    let summary = service.summarize(&data.dishes.iter().map(|d| d.id).collect::<Vec<_>>())?;
    if summary.text.is_empty() {
        return Err(invalid("食材汇总为空"));
    }
    drop(service);
    let mut reopened = MenuService::open(directory)?;
    if reopened.install_builtin_catalog(executable)? != 0 || reopened.snapshot()? != data {
        return Err(invalid("重启后菜单变化"));
    }
    let report = serde_json::json!({
        "dishes": data.dishes.len(), "ingredients": data.ingredients.len(),
        "links": data.dish_ingredients.len(), "categories": data.categories.len(),
        "dishGroups": data.dish_groups.len(), "ingredientGroups": data.ingredient_groups.len(),
        "readableImages": data.dishes.len(), "readableThumbnails": data.dishes.len(),
        "meatNameMatches": data.dishes.iter().filter(|d| d.name.contains('肉')).count(),
        "schemaVersion": crate::database::SCHEMA_VERSION, "reopenUnchanged": true,
        "quantitySummaryChecked": true,
    });
    std::fs::write(
        directory.join("verification.json"),
        serde_json::to_vec_pretty(&report).map_err(invalid)?,
    )?;
    Ok(())
}

#[derive(Deserialize)]
struct Catalog {
    ingredients: Vec<Ingredient>,
    dishes: Vec<Dish>,
}
#[derive(Deserialize)]
struct Ingredient {
    name: String,
    unit: String,
    note: Option<String>,
    aliases: Vec<String>,
}
#[derive(Deserialize)]
struct Dish {
    id: i64,
    name: String,
    category: Option<String>,
    minutes: Option<i64>,
    cooking: i64,
    preparation: i64,
    rows: Vec<Amount>,
}
#[derive(Deserialize)]
struct Amount {
    name: String,
    quantity: Option<String>,
    note: Option<String>,
    optional: bool,
}
#[derive(Deserialize)]
struct Groups {
    dishes: BTreeMap<String, DishGroup>,
    ingredients: BTreeMap<String, Option<String>>,
}
#[derive(Deserialize)]
struct DishGroup {
    group: String,
    category: String,
}
fn invalid(message: impl std::fmt::Display) -> Error {
    business(
        "builtin_catalog",
        format!("内置菜单资源无效，请重新获取完整程序：{message}"),
    )
}
fn group(tx: &Connection, table: &str, name: &str) -> Result<i64> {
    if let Some(id) = tx
        .query_row(
            &format!("SELECT id FROM {table} WHERE name=?1"),
            [name],
            |r| r.get(0),
        )
        .optional()?
    {
        return Ok(id);
    }
    tx.execute(&format!("INSERT INTO {table}(name,position) VALUES (?1,(SELECT COALESCE(MAX(position),-1)+1 FROM {table}))"), [name])?;
    Ok(tx.last_insert_rowid())
}
fn ingredient(
    tx: &Connection,
    spec: &Ingredient,
    group_name: Option<&str>,
    fresh: bool,
    fruit: bool,
) -> Result<i64> {
    // Preserve custom units. A separately named ingredient retains the preset's quantity meaning.
    let mut name = spec.name.clone();
    for suffix in 0..1000 {
        let found: Option<(i64, String)> = tx.query_row(
            "SELECT id,unit FROM ingredients i WHERE name=?1 COLLATE NOCASE OR EXISTS(SELECT 1 FROM ingredient_aliases a WHERE a.ingredient_id=i.id AND a.name=?1 COLLATE NOCASE)",
            [&name], |r| Ok((r.get(0)?, r.get(1)?)),
        ).optional()?;
        match found {
            Some((id, unit)) if unit == spec.unit || fruit => {
                if fresh {
                    if let Some(group_name) = group_name {
                        tx.execute(
                            "UPDATE ingredients SET group_id=?1 WHERE id=?2 AND group_id IS NULL",
                            params![group(tx, "ingredient_groups", group_name)?, id],
                        )?;
                    }
                }
                return Ok(id);
            }
            Some(_) => {
                name = if suffix == 0 {
                    format!("{}（{}）", spec.name, spec.unit)
                } else {
                    format!("{}（{}·{}）", spec.name, spec.unit, suffix + 1)
                };
            }
            None => {
                let group_id = group_name
                    .map(|n| group(tx, "ingredient_groups", n))
                    .transpose()?;
                tx.execute(
                    "INSERT INTO ingredients(name,unit,note,group_id) VALUES (?1,?2,?3,?4)",
                    params![name, spec.unit, spec.note, group_id],
                )?;
                let id = tx.last_insert_rowid();
                if name == spec.name {
                    for alias in &spec.aliases {
                        let occupied: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM ingredients WHERE name=?1 COLLATE NOCASE UNION ALL SELECT 1 FROM ingredient_aliases WHERE name=?1 COLLATE NOCASE)", [alias], |r| r.get(0))?;
                        if !occupied {
                            tx.execute(
                                "INSERT INTO ingredient_aliases(ingredient_id,name) VALUES (?1,?2)",
                                params![id, alias],
                            )?;
                        }
                    }
                }
                return Ok(id);
            }
        }
    }
    Err(invalid("食材名称冲突过多"))
}

fn store_detail(root: &Path, art: &images::CatalogArt, bytes: &[u8]) -> Result<()> {
    if images::store_bytes(root, bytes)? != art.reference {
        return Err(invalid("配图摘要不匹配"));
    }
    Ok(())
}

// Local dish IDs and names can change. Only replace exact known image identities.
fn upgrade_details(
    tx: &Connection,
    root: &Path,
    picture: &mut impl FnMut(i64) -> Result<Vec<u8>>,
) -> Result<bool> {
    let mut query =
        tx.prepare("SELECT DISTINCT image_ref FROM dishes WHERE image_ref LIKE '%.png'")?;
    let references = query
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<std::collections::BTreeSet<_>>>()?;
    let mut changed = false;
    for art in images::CATALOG_ART {
        let Some(old) = art.legacy_reference.filter(|key| references.contains(*key)) else {
            continue;
        };
        store_detail(root, art, &picture(art.id)?)?;
        tx.execute(
            "UPDATE dishes SET image_ref=?1 WHERE image_ref=?2",
            [art.reference, old],
        )?;
        changed = true;
    }
    tx.execute(
        "INSERT OR IGNORE INTO installed_catalogs(name) VALUES (?1)",
        [DETAIL_KEY],
    )?;
    Ok(changed)
}

impl MenuService {
    /// `source` is the packaged EXE (ZIP overlay), or a development image directory.
    pub fn install_builtin_catalog(&mut self, source: &Path) -> Result<usize> {
        let installed: bool = self.db.connection.query_row(
            "SELECT COUNT(*)=2 FROM installed_catalogs WHERE name IN (?1,?2)",
            [CATALOG_KEY, DETAIL_KEY],
            |r| r.get(0),
        )?;
        if installed {
            return Ok(0);
        }
        let catalog: Catalog = serde_json::from_str(CATALOG).map_err(invalid)?;
        let groups: Groups = serde_json::from_str(GROUPS).map_err(invalid)?;
        let mut archive = None;
        self.install_catalog(&catalog, &groups, |id| {
            let mut reader: Box<dyn Read + '_> = if source.is_dir() {
                Box::new(File::open(source.join(format!("{id}.jpg")))?)
            } else {
                if archive.is_none() {
                    archive = Some(ZipArchive::new(File::open(source)?).map_err(invalid)?);
                }
                Box::new(
                    archive
                        .as_mut()
                        .unwrap()
                        .by_name(&format!("images/{id}.jpg"))
                        .map_err(invalid)?,
                )
            };
            let mut bytes = Vec::new();
            reader
                .by_ref()
                .take(images::MAX_IMAGE as u64 + 1)
                .read_to_end(&mut bytes)?;
            Ok(bytes)
        })
    }

    fn install_catalog(
        &mut self,
        catalog: &Catalog,
        groups: &Groups,
        mut picture: impl FnMut(i64) -> Result<Vec<u8>>,
    ) -> Result<usize> {
        let root = self.db.path().parent().unwrap().to_owned();
        let mut upgraded = false;
        let added = self.db.write(|tx| {
            upgraded = upgrade_details(tx, &root, &mut picture)?;
            let installed: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM installed_catalogs WHERE name=?1)", [CATALOG_KEY], |r| r.get(0))?;
            if installed { return Ok(0); }
            let fresh: bool = tx.query_row("SELECT NOT EXISTS(SELECT 1 FROM dishes) AND NOT EXISTS(SELECT 1 FROM meal_records)", [], |r| r.get(0))?;
            let mut ingredients = BTreeMap::new();
            let mut added = 0;
            for dish in &catalog.dishes {
                let fruit = dish.category.as_deref() == Some("水果");
                let exists: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM dishes WHERE name=?1 COLLATE NOCASE)", [&dish.name], |r| r.get(0))?;
                if exists { continue; }
                if fruit && tx.query_row("SELECT EXISTS(SELECT 1 FROM ingredient_aliases WHERE name=?1 COLLATE NOCASE)", [&dish.name], |r| r.get::<_,bool>(0))? { continue; }
                let placement = groups.dishes.get(&dish.name).ok_or_else(|| invalid("缺少菜品分类"))?;
                let group_id = group(tx, "dish_groups", &placement.group)?;
                let category_id = match tx.query_row("SELECT id FROM categories WHERE group_id=?1 AND name=?2", params![group_id, placement.category], |r| r.get::<_,i64>(0)).optional()? {
                    Some(id) => id,
                    None => {
                        tx.execute("INSERT INTO categories(name,group_id,position) VALUES (?1,?2,(SELECT COALESCE(MAX(position),-1)+1 FROM categories WHERE group_id=?2))", params![placement.category, group_id])?;
                        tx.last_insert_rowid()
                    }
                };
                let mut rows = Vec::new();
                for row in &dish.rows {
                    let id = match ingredients.get(&row.name) {
                        Some(id) => *id,
                        None => {
                            let spec = catalog.ingredients.iter().find(|i| i.name == row.name).ok_or_else(|| invalid("缺少食材"))?;
                            let id = ingredient(tx, spec, groups.ingredients.get(&row.name).and_then(|g| g.as_deref()), fresh, fruit)?;
                            ingredients.insert(row.name.clone(), id);
                            id
                        }
                    };
                    let amount = row.quantity.as_ref().map(|q| q.parse::<Quantity>().map(Quantity::scaled).map_err(invalid)).transpose()?;
                    rows.push((id, amount, &row.note, row.optional));
                }
                let art = images::CATALOG_ART.iter().find(|a| a.id == dish.id).ok_or_else(|| invalid("缺少配图索引"))?;
                store_detail(&root, art, &picture(dish.id)?)?;
                let reference = art.reference;
                tx.execute("INSERT INTO dishes(name,image_ref,cooking_difficulty,preparation_difficulty,estimated_minutes,category_id,fruit) VALUES (?1,?2,?3,?4,?5,?6,?7)", params![dish.name, reference, dish.cooking, dish.preparation, dish.minutes, category_id, fruit])?;
                let dish_id = tx.last_insert_rowid();
                for (ingredient_id, quantity, note, optional) in rows {
                    tx.execute("INSERT INTO dish_ingredients(dish_id,ingredient_id,quantity_micros,note,optional) VALUES (?1,?2,?3,?4,?5)", params![dish_id, ingredient_id, quantity, note, optional])?;
                }
                added += 1;
            }
            tx.execute("DELETE FROM pending_examples", [])?;
            tx.execute("INSERT INTO installed_catalogs(name) VALUES (?1)", [CATALOG_KEY])?;
            Ok(added)
        })?;
        if upgraded {
            // The old files are safe to collect only after the new references commit.
            let _ = self.cleanup_images();
        }
        Ok(added)
    }
}

#[cfg(test)]
mod tests;
