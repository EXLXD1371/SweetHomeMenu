//! Local application services. DTO quantities are decimal strings across IPC.
use crate::{
    database::{Database, Error, Result},
    images,
    quantity::{Quantity, MAX_SCALED, SCALE},
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Category {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub group_id: i64,
    #[serde(default)]
    pub position: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Group {
    pub id: i64,
    pub name: String,
    pub position: i64,
    #[serde(default)]
    pub fruit_default: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ingredient {
    #[serde(default)]
    pub group_id: Option<i64>,
    pub id: i64,
    pub name: String,
    pub unit: String,
    pub image: Option<String>,
    pub note: Option<String>,
    pub aliases: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Dish {
    #[serde(default)]
    pub fruit: bool,
    pub id: i64,
    pub name: String,
    pub image: Option<String>,
    pub cooking: i64,
    pub preparation: i64,
    pub minutes: Option<i64>,
    pub category_id: Option<i64>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Link {
    pub dish_id: i64,
    pub ingredient_id: i64,
    pub quantity: Option<String>,
    pub note: Option<String>,
    pub optional: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Snapshot {
    #[serde(default)]
    pub meal_records: Vec<crate::records::MealRecord>,
    #[serde(default)]
    pub dish_groups: Vec<Group>,
    #[serde(default)]
    pub ingredient_groups: Vec<Group>,
    pub categories: Vec<Category>,
    pub ingredients: Vec<Ingredient>,
    pub dishes: Vec<Dish>,
    pub dish_ingredients: Vec<Link>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DishInput {
    #[serde(default)]
    pub fruit: Option<bool>,
    pub id: Option<i64>,
    pub name: String,
    pub image: Option<String>,
    pub cooking: i64,
    pub preparation: i64,
    pub minutes: Option<i64>,
    pub category_id: Option<i64>,
    pub rows: Vec<RowInput>,
    #[serde(default)]
    pub allow_duplicate: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RowInput {
    pub ingredient_id: i64,
    pub quantity: Option<String>,
    pub note: Option<String>,
    pub optional: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IngredientInput {
    #[serde(default)]
    pub group_id: Option<i64>,
    pub id: Option<i64>,
    pub name: String,
    pub unit: String,
    pub image: Option<String>,
    pub note: Option<String>,
    pub aliases: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MergePreview {
    pub source: Ingredient,
    pub target: Ingredient,
    pub before: Vec<Link>,
    pub after: Vec<Link>,
    pub dishes: Vec<Category>,
    pub aliases: Vec<String>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub text: String,
}

pub struct MenuService {
    pub(crate) db: Database,
}
pub(crate) fn business(code: &'static str, message: impl Into<String>) -> Error {
    Error::Business(code, message.into())
}
pub(crate) fn label(value: &str, field: &str) -> Result<String> {
    let value = value.trim();
    if value.is_empty() || value.contains('\0') {
        return Err(business("validation", format!("{field}不能为空")));
    }
    Ok(value.to_owned())
}
fn note(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}
fn quantity(value: Option<&str>) -> Result<Option<i64>> {
    value
        .filter(|v| !v.trim().is_empty())
        .map(|v| {
            v.parse::<Quantity>()
                .map(Quantity::scaled)
                .map_err(|e| business("validation", e.to_string()))
        })
        .transpose()
}
fn decimal(value: i128) -> String {
    let whole = value / i128::from(SCALE);
    let fraction = value % i128::from(SCALE);
    if fraction == 0 {
        whole.to_string()
    } else {
        format!("{whole}.{}", format!("{fraction:06}").trim_end_matches('0'))
    }
}
pub(crate) fn must_exist(c: &Connection, table: &str, id: i64) -> Result<()> {
    if id <= 0
        || !c.query_row(
            &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id=?1)"),
            [id],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Err(business("not_found", "记录已不存在，请刷新后重试"));
    }
    Ok(())
}

pub(crate) fn snapshot(c: &Connection) -> Result<Snapshot> {
    let categories = c
        .prepare("SELECT id,name,group_id,position FROM categories ORDER BY position,id")?
        .query_map([], |r| {
            Ok(Category {
                id: r.get(0)?,
                name: r.get(1)?,
                group_id: r.get(2)?,
                position: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut ingredients = c
        .prepare("SELECT id,name,unit,image_ref,note,group_id FROM ingredients ORDER BY name,id")?
        .query_map([], |r| {
            Ok(Ingredient {
                id: r.get(0)?,
                name: r.get(1)?,
                unit: r.get(2)?,
                image: r.get(3)?,
                note: r.get(4)?,
                aliases: vec![],
                group_id: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for ingredient in &mut ingredients {
        ingredient.aliases = c
            .prepare("SELECT name FROM ingredient_aliases WHERE ingredient_id=?1 ORDER BY id")?
            .query_map([ingredient.id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
    }
    let dishes = c.prepare("SELECT id,name,image_ref,cooking_difficulty,preparation_difficulty,estimated_minutes,category_id,fruit FROM dishes ORDER BY id DESC")?.query_map([], |r| Ok(Dish {id:r.get(0)?,name:r.get(1)?,image:r.get(2)?,cooking:r.get(3)?,preparation:r.get(4)?,minutes:r.get(5)?,category_id:r.get(6)?,fruit:r.get(7)?}))?.collect::<rusqlite::Result<_>>()?;
    let dish_ingredients = c.prepare("SELECT dish_id,ingredient_id,quantity_micros,note,optional FROM dish_ingredients ORDER BY dish_id,ingredient_id")?.query_map([], |r| Ok(Link {dish_id:r.get(0)?,ingredient_id:r.get(1)?,quantity:r.get::<_,Option<i64>>(2)?.map(|v| decimal(i128::from(v))),note:r.get(3)?,optional:r.get(4)?}))?.collect::<rusqlite::Result<_>>()?;
    Ok(Snapshot {
        meal_records: crate::records::records(c, "0001-01-01", "9999-12-31")?,
        dish_groups: crate::management::groups(c, "dish_groups")?,
        ingredient_groups: crate::management::groups(c, "ingredient_groups")?,
        categories,
        ingredients,
        dishes,
        dish_ingredients,
    })
}

fn fruit_ingredient(tx: &Connection, name: &str) -> Result<i64> {
    if let Some(id) = tx
        .query_row("SELECT id FROM ingredients WHERE name=?1", [name], |r| {
            r.get(0)
        })
        .optional()?
    {
        return Ok(id);
    }
    if let Some(existing) = tx.query_row("SELECT i.name FROM ingredient_aliases a JOIN ingredients i ON i.id=a.ingredient_id WHERE a.name=?1", [name], |r| r.get::<_,String>(0)).optional()? {
        return Err(business("name_conflict", format!("该名称是「{existing}」的别名，请使用食材的正式名称")));
    }
    tx.execute(
        "INSERT INTO ingredients(name,unit) VALUES (?1,'个')",
        [name],
    )?;
    Ok(tx.last_insert_rowid())
}

impl MenuService {
    pub fn install_fruit_catalog(&mut self) -> Result<()> {
        let root = self.db.path().parent().unwrap().to_owned();
        let pending: bool = self.db.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM pending_examples)",
            [],
            |r| r.get(0),
        )?;
        if !pending {
            return Ok(());
        }
        self.db.write(|tx| {
            let category: Option<i64> = tx.query_row("SELECT c.id FROM categories c JOIN dish_groups g ON g.id=c.group_id WHERE g.fruit_default=1 ORDER BY c.position,c.id LIMIT 1", [], |r| r.get(0)).optional()?;
            for fruit in images::FRUIT_ART {
                let name = fruit.name;
                if tx.execute("DELETE FROM pending_examples WHERE name=?1", [name])? == 0 {
                    continue;
                }
                let Some(category_id) = category else { continue };
                let exists: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM dishes WHERE name=?1 UNION ALL SELECT 1 FROM ingredient_aliases WHERE name=?1)",
                    [name], |r| r.get(0),
                )?;
                if exists { continue; }
                let ingredient_id = fruit_ingredient(tx, name)?;
                let image = images::store_bytes(&root, fruit.original)?;
                if image != fruit.reference {
                    return Err(Error::Integrity("水果配图摘要不匹配".into()));
                }
                tx.execute("INSERT INTO dishes(name,image_ref,category_id,fruit) VALUES (?1,?2,?3,1)", params![name,image,category_id])?;
                tx.execute("INSERT INTO dish_ingredients(dish_id,ingredient_id) VALUES (?1,?2)", params![tx.last_insert_rowid(), ingredient_id])?;
            }
            Ok(())
        })
    }

    pub fn open(directory: impl AsRef<Path>) -> Result<Self> {
        Ok(Self {
            db: Database::open(directory)?,
        })
    }
    pub fn snapshot(&self) -> Result<Snapshot> {
        let tx = self.db.connection.unchecked_transaction()?;
        let data = snapshot(&tx)?;
        tx.commit()?;
        Ok(data)
    }
    pub fn read_image(&self, reference: &str) -> Result<String> {
        self.read_image_variant(reference, false)
    }
    pub fn read_thumbnail(&self, reference: &str) -> Result<String> {
        self.read_image_variant(reference, true)
    }
    fn read_image_variant(&self, reference: &str, thumbnail: bool) -> Result<String> {
        let referenced: bool = self.db.connection.query_row("SELECT EXISTS(SELECT 1 FROM dishes WHERE image_ref=?1 UNION ALL SELECT 1 FROM ingredients WHERE image_ref=?1)", [reference], |r| r.get(0))?;
        if !referenced {
            return Err(business("not_found", "图片未被引用"));
        }
        let root = self.db.path().parent().unwrap();
        if thumbnail {
            images::thumbnail(root, reference)
        } else {
            images::read(root, reference)
        }
    }
    pub fn save_dish(&mut self, input: DishInput) -> Result<i64> {
        let name = label(&input.name, "菜名")?;
        if !(1..=5).contains(&input.cooking)
            || !(1..=5).contains(&input.preparation)
            || input.minutes.is_some_and(|v| v <= 0)
        {
            return Err(business("validation", "难度须为 1–5 星，耗时须为正整数"));
        }
        let root = self.db.path().parent().unwrap().to_path_buf();
        self.db.write(|tx| {
            if let Some(id) = input.id { must_exist(tx, "dishes", id)?; }
            if let Some(id) = input.category_id { must_exist(tx, "categories", id)?; }
            let fruit = if let Some(fruit) = input.fruit { fruit } else if let Some(id) = input.id { tx.query_row("SELECT fruit FROM dishes WHERE id=?1", [id], |r| r.get(0))? } else { tx.query_row("SELECT EXISTS(SELECT 1 FROM categories c JOIN dish_groups g ON g.id=c.group_id WHERE c.id=?1 AND g.fruit_default=1)", [input.category_id], |r| r.get(0))? };
            let rows = if fruit {
                let preserved = if let Some(id)=input.id {
                    tx.query_row("SELECT r.ingredient_id,r.quantity_micros,r.note,r.optional FROM dishes d JOIN dish_ingredients r ON r.dish_id=d.id WHERE d.id=?1 AND d.fruit=1 AND d.name=?2 COLLATE NOCASE",params![id,name],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,Option<i64>>(1)?,r.get::<_,Option<String>>(2)?,r.get::<_,bool>(3)?))).optional()?
                } else {None};
                vec![if let Some(row)=preserved {row} else {(fruit_ingredient(tx, &name)?, None, None, false)}]
            } else {
                if input.rows.is_empty() {
                    return Err(business("validation", "请至少添加一种食材"));
                }
                let mut used = BTreeSet::new();
                input
                    .rows
                    .iter()
                    .map(|row| {
                        if !used.insert(row.ingredient_id) {
                            return Err(business("validation", "不能重复添加同一种食材"));
                        }
                        Ok((
                            row.ingredient_id,
                            quantity(row.quantity.as_deref())?,
                            note(row.note.as_deref()),
                            row.optional,
                        ))
                    })
                    .collect::<Result<Vec<_>>>()?
            };
            for row in &rows { must_exist(tx, "ingredients", row.0)?; }
            let duplicate: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM dishes WHERE name=?1 COLLATE NOCASE AND (?2 IS NULL OR id<>?2))", params![name, input.id], |r| r.get(0))?;
            if duplicate && !input.allow_duplicate { return Err(business("duplicate_dish", "已有同名菜品，仍然保存吗？")); }
            let image = images::store(&root, input.image.as_deref())?;
            let id = if let Some(id) = input.id {
                tx.execute("UPDATE dishes SET name=?1,image_ref=?2,cooking_difficulty=?3,preparation_difficulty=?4,estimated_minutes=?5,category_id=?6,fruit=?8 WHERE id=?7", params![name,image,input.cooking,input.preparation,input.minutes,input.category_id,id,fruit])?;
                tx.execute("DELETE FROM dish_ingredients WHERE dish_id=?1", [id])?; id
            } else {
                tx.execute("INSERT INTO dishes(name,image_ref,cooking_difficulty,preparation_difficulty,estimated_minutes,category_id,fruit) VALUES (?1,?2,?3,?4,?5,?6,?7)", params![name,image,input.cooking,input.preparation,input.minutes,input.category_id,fruit])?; tx.last_insert_rowid()
            };
            for (ingredient_id, quantity, note, optional) in rows {
                tx.execute("INSERT INTO dish_ingredients VALUES (?1,?2,?3,?4,?5)", params![id,ingredient_id,quantity,note,optional])?;
            }
            Ok(id)
        })
    }
    pub fn delete_dish(&mut self, id: i64) -> Result<()> {
        self.db.write(|tx| {
            must_exist(tx, "dishes", id)?;
            tx.execute("DELETE FROM dishes WHERE id=?1", [id])?;
            Ok(())
        })
    }
    pub fn save_category(&mut self, id: Option<i64>, name: &str) -> Result<i64> {
        let parent = if let Some(id) = id {
            self.db.connection.query_row(
                "SELECT group_id FROM categories WHERE id=?1",
                [id],
                |r| r.get(0),
            )?
        } else {
            let existing: Option<i64> = self
                .db
                .connection
                .query_row(
                    "SELECT id FROM dish_groups WHERE name=?1",
                    [name.trim()],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(parent) = existing {
                parent
            } else {
                self.save_group(crate::management::Entity::DishGroup, None, name)?
            }
        };
        self.save_subcategory(id, name, parent)
    }
    pub fn delete_category(&mut self, id: i64) -> Result<()> {
        self.db.write(|tx| {
            must_exist(tx, "categories", id)?;
            tx.execute("DELETE FROM categories WHERE id=?1", [id])?;
            Ok(())
        })
    }
    pub fn save_ingredient(&mut self, input: IngredientInput) -> Result<i64> {
        let name = label(&input.name, "食材名称")?;
        let unit = label(&input.unit, "单位")?;
        if let Some(id) = input.group_id {
            must_exist(&self.db.connection, "ingredient_groups", id)?;
        }
        let mut names = BTreeSet::from([name.to_ascii_lowercase()]);
        let mut aliases = vec![];
        for alias in &input.aliases {
            let alias = label(alias, "别名")?;
            if names.insert(alias.to_ascii_lowercase()) {
                aliases.push(alias);
            }
        }
        let root = self.db.path().parent().unwrap().to_path_buf();
        self.db.write(|tx| {
            if let Some(id) = input.id {
                must_exist(tx,"ingredients",id)?;
                let conflicts: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM dish_ingredients r JOIN dishes d ON d.id=r.dish_id WHERE r.ingredient_id=?1 AND d.fruit=1 AND d.name<>?2 COLLATE NOCASE)", params![id,name], |r| r.get(0))?;
                if conflicts { return Err(business("referenced", "请先在水果菜品中修改名称，再修改原食材")); }
                let old: String = tx.query_row("SELECT unit FROM ingredients WHERE id=?1",[id],|r|r.get(0))?;
                let used: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM dish_ingredients WHERE ingredient_id=?1)",[id],|r|r.get(0))?;
                if used && old != unit { return Err(business("referenced", "食材已被菜品引用，不能直接修改单位")); }
            }
            for candidate in std::iter::once(&name).chain(aliases.iter()) {
                let collision: Option<(i64,String)> = tx.query_row("SELECT id,name FROM ingredients WHERE (name=?1 COLLATE NOCASE OR id IN (SELECT ingredient_id FROM ingredient_aliases WHERE name=?1 COLLATE NOCASE)) AND (?2 IS NULL OR id<>?2) LIMIT 1",params![candidate,input.id],|r|Ok((r.get(0)?,r.get(1)?))).optional()?;
                if let Some((_, existing)) = collision { return Err(business("name_conflict",format!("名称或别名已属于「{existing}」，请使用已有食材"))); }
            }
            let image = images::store(&root,input.image.as_deref())?;
            let note = note(input.note.as_deref());
            let id = if let Some(id) = input.id {
                tx.execute("DELETE FROM ingredient_aliases WHERE ingredient_id=?1",[id])?;
                tx.execute("UPDATE ingredients SET name=?1,unit=?2,image_ref=?3,note=?4,group_id=?6 WHERE id=?5",params![name,unit,image,note,id,input.group_id])?; id
            } else {
                tx.execute("INSERT INTO ingredients(name,unit,image_ref,note,group_id) VALUES (?1,?2,?3,?4,?5)",params![name,unit,image,note,input.group_id])?; tx.last_insert_rowid()
            };
            for alias in aliases { tx.execute("INSERT INTO ingredient_aliases(ingredient_id,name) VALUES (?1,?2)",params![id,alias])?; }
            Ok(id)
        })
    }
    pub fn delete_ingredient(&mut self, id: i64) -> Result<()> {
        self.db.write(|tx| {
            must_exist(tx, "ingredients", id)?;
            let used: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM dish_ingredients WHERE ingredient_id=?1)",
                [id],
                |r| r.get(0),
            )?;
            if used {
                return Err(business(
                    "referenced",
                    "食材已被引用，请先在菜品中替换或合并食材",
                ));
            }
            tx.execute("DELETE FROM ingredients WHERE id=?1", [id])?;
            Ok(())
        })
    }
    pub fn preview_merge(&self, source: i64, target: i64) -> Result<MergePreview> {
        merge_preview(&self.snapshot()?, source, target)
    }
    pub fn merge_ingredients(&mut self, expected: MergePreview) -> Result<()> {
        self.db.write(|tx| {
            let current = merge_preview(&snapshot(tx)?,expected.source.id,expected.target.id)?;
            if current != expected { return Err(business("stale_preview","相关数据已变化，请重新预览合并")); }
            for row in &current.after {
                tx.execute("INSERT INTO dish_ingredients(dish_id,ingredient_id,quantity_micros,note,optional) VALUES (?1,?2,?3,?4,?5) ON CONFLICT(dish_id,ingredient_id) DO UPDATE SET quantity_micros=excluded.quantity_micros,note=excluded.note,optional=excluded.optional",params![row.dish_id,row.ingredient_id,quantity(row.quantity.as_deref())?,row.note,row.optional])?;
            }
            tx.execute("DELETE FROM dish_ingredients WHERE ingredient_id=?1",[current.source.id])?;
            tx.execute("DELETE FROM ingredients WHERE id=?1",[current.source.id])?;
            tx.execute("DELETE FROM ingredient_aliases WHERE ingredient_id=?1",[current.target.id])?;
            for alias in current.aliases {
                tx.execute("INSERT INTO ingredient_aliases(ingredient_id,name) VALUES (?1,?2)",params![current.target.id,alias])?;
            }
            Ok(())
        })
    }
    pub fn summarize(&self, ids: &[i64]) -> Result<Summary> {
        summarize(&self.snapshot()?, ids)
    }
    /// Only remove content-addressed image files absent from both entity tables.
    /// The same write lock protects image publication and cleanup across app instances.
    pub fn cleanup_images(&mut self) -> Result<()> {
        let root = self.db.path().parent().unwrap().to_path_buf();
        self.db.write(|tx| {
            let data = snapshot(tx)?;
            let used: BTreeSet<_> = data
                .dishes
                .iter()
                .filter_map(|d| d.image.as_deref())
                .chain(data.ingredients.iter().filter_map(|i| i.image.as_deref()))
                .collect();
            for entry in std::fs::read_dir(root.join("images"))? {
                let entry = entry?;
                let reference = format!("images/{}", entry.file_name().to_string_lossy());
                if entry.file_type()?.is_file()
                    && images::valid_reference(&reference)
                    && !used.contains(reference.as_str())
                {
                    std::fs::remove_file(entry.path())?;
                }
            }
            let thumbnails = root.join("thumbnails-v1");
            if thumbnails.is_dir() {
                let hashes: BTreeSet<_> = used
                    .iter()
                    .filter_map(|r| r.strip_prefix("images/")?.split('.').next())
                    .collect();
                for entry in std::fs::read_dir(thumbnails)? {
                    let entry = entry?;
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    if entry.file_type()?.is_file()
                        && name.ends_with(".jpg")
                        && !hashes.contains(name.trim_end_matches(".jpg"))
                    {
                        std::fs::remove_file(entry.path())?;
                    }
                }
            }
            Ok(())
        })
    }
}

fn merge_preview(data: &Snapshot, source: i64, target: i64) -> Result<MergePreview> {
    if source == target {
        return Err(business("validation", "请选择不同的目标食材"));
    }
    let find = |id| {
        data.ingredients
            .iter()
            .find(|i| i.id == id)
            .cloned()
            .ok_or_else(|| business("not_found", "食材已不存在"))
    };
    let source = find(source)?;
    let target = find(target)?;
    if source.unit != target.unit {
        return Err(business(
            "unit_mismatch",
            "不同单位不能直接合并，请逐道菜重新确认用量并替换",
        ));
    }
    let affected: BTreeSet<_> = data
        .dish_ingredients
        .iter()
        .filter(|r| r.ingredient_id == source.id)
        .map(|r| r.dish_id)
        .collect();
    if data.dishes.iter().any(|d| {
        d.fruit
            && d.name != target.name
            && data
                .dish_ingredients
                .iter()
                .any(|r| r.dish_id == d.id && r.ingredient_id == source.id)
    }) {
        return Err(business(
            "referenced",
            "水果菜品只能引用同名食材，不能合并到其他食材",
        ));
    }
    let before: Vec<_> = data
        .dish_ingredients
        .iter()
        .filter(|r| {
            affected.contains(&r.dish_id) && [source.id, target.id].contains(&r.ingredient_id)
        })
        .cloned()
        .collect();
    let mut after = vec![];
    for id in affected {
        let rows: Vec<_> = before.iter().filter(|r| r.dish_id == id).collect();
        let mut total = 0_i128;
        let mut known = false;
        let mut notes = vec![];
        for row in &rows {
            if let Some(value) = quantity(row.quantity.as_deref())? {
                known = true;
                total += i128::from(value);
            }
            if let Some(text) = &row.note {
                notes.push(text.clone());
            } else if row.quantity.is_none() {
                notes.push("用量未指定".into());
            }
        }
        if total > i128::from(MAX_SCALED) {
            return Err(business(
                "quantity_overflow",
                "合并后的单条用量超过一万亿，无法合并",
            ));
        }
        after.push(Link {
            dish_id: id,
            ingredient_id: target.id,
            quantity: known.then(|| decimal(total)),
            note: (!notes.is_empty()).then(|| notes.join("；")),
            optional: rows.iter().all(|r| r.optional),
        });
    }
    let mut aliases = target.aliases.clone();
    aliases.push(source.name.clone());
    aliases.extend(source.aliases.clone());
    let mut seen = BTreeSet::from([target.name.to_ascii_lowercase()]);
    aliases.retain(|v| seen.insert(v.to_ascii_lowercase()));
    let dishes = data
        .dishes
        .iter()
        .filter(|d| after.iter().any(|r| r.dish_id == d.id))
        .map(|d| Category {
            id: d.id,
            name: d.name.clone(),
            group_id: 0,
            position: 0,
        })
        .collect();
    Ok(MergePreview {
        source,
        target,
        before,
        after,
        dishes,
        aliases,
    })
}

fn summarize(data: &Snapshot, ids: &[i64]) -> Result<Summary> {
    let selected: BTreeSet<_> = ids.iter().copied().collect();
    if selected.is_empty() {
        return Err(business("validation", "请至少选择一道菜"));
    }
    for id in &selected {
        if !data.dishes.iter().any(|d| d.id == *id) {
            return Err(business("not_found", "所选菜品已删除，请刷新列表"));
        }
    }
    let mut groups: BTreeMap<(bool, i64), (i128, bool, Vec<String>)> = BTreeMap::new();
    for row in data
        .dish_ingredients
        .iter()
        .filter(|r| selected.contains(&r.dish_id))
    {
        let group = groups.entry((row.optional, row.ingredient_id)).or_default();
        if let Some(value) = quantity(row.quantity.as_deref())? {
            group.0 += i128::from(value);
            group.1 = true;
        }
        let dish = data.dishes.iter().find(|d| d.id == row.dish_id).unwrap();
        if let Some(note) = &row.note {
            group.2.push(format!("{note}（来自{}）", dish.name));
        } else if row.quantity.is_none() {
            group.2.push(format!("用量未指定（来自{}）", dish.name));
        }
    }
    let names = data
        .dishes
        .iter()
        .filter(|d| selected.contains(&d.id))
        .map(|d| d.name.as_str())
        .collect::<Vec<_>>()
        .join("、");
    let mut text = format!("这一餐：{names}\n按每道菜原录入的一份用量汇总\n");
    for optional in [false, true] {
        text.push_str(if optional {
            "\n可选食材\n"
        } else {
            "\n必需食材\n"
        });
        let mut any = false;
        for ((is_optional, id), (total, known, notes)) in &groups {
            if *is_optional != optional {
                continue;
            }
            any = true;
            let ingredient = data
                .ingredients
                .iter()
                .find(|i| i.id == *id)
                .ok_or_else(|| business("integrity", "食材引用缺失"))?;
            let mut parts = vec![];
            if *known {
                parts.push(format!("{} {}", decimal(*total), ingredient.unit));
            }
            parts.extend(notes.clone());
            text.push_str(&format!("{}：{}\n", ingredient.name, parts.join("；")));
        }
        if !any {
            text.push_str("无\n");
        }
    }
    Ok(Summary { text })
}

#[cfg(test)]
mod tests;
