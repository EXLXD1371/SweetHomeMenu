//! Apply a reviewed, complete grouping plan without changing recipe contents.
//! Usage: apply_grouping DATA_DIR SOURCE_JSON PLAN_JSON REPORT_DIR
use rusqlite::{params, types::ValueRef, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
};
use sweethome_core::{
    backup,
    database::{Database, Error, Result},
    service::MenuService,
};

const TABLES: [&str; 7] = [
    "dish_groups",
    "categories",
    "ingredient_groups",
    "ingredients",
    "ingredient_aliases",
    "dishes",
    "dish_ingredients",
];
fn fail(message: impl Into<String>) -> Error {
    Error::Business("grouping_plan", message.into())
}
fn canonical(mut value: Value) -> Value {
    for table in TABLES {
        if let Some(rows) = value[table].as_array_mut() {
            rows.sort_by_key(Value::to_string);
        }
    }
    value
}
fn raw(c: &Connection) -> Result<Value> {
    let mut value =
        json!({"schemaVersion": c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?});
    for table in TABLES {
        let mut statement = c.prepare(&format!("SELECT * FROM {table}"))?;
        let columns: Vec<_> = statement.column_names().map(|n| n.to_string()).collect();
        let rows = statement
            .query_map([], |row| {
                let mut item = serde_json::Map::new();
                for (at, column) in columns.iter().enumerate() {
                    let v = match row.get_ref(at)? {
                        ValueRef::Null => Value::Null,
                        ValueRef::Integer(n) => json!(n),
                        ValueRef::Real(n) => json!(n),
                        ValueRef::Text(s) => json!(String::from_utf8_lossy(s)),
                        ValueRef::Blob(_) => return Err(rusqlite::Error::InvalidQuery),
                    };
                    item.insert(column.clone(), v);
                }
                Ok(Value::Object(item))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        value[table] = json!(rows);
    }
    Ok(canonical(value))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Plan {
    new_categories: Vec<NewCategory>,
    ingredients: Vec<IngredientMove>,
    dishes: Vec<DishMove>,
}
#[derive(Deserialize)]
struct NewCategory {
    group: String,
    name: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IngredientMove {
    id: i64,
    name: String,
    from_group_id: Option<i64>,
    group: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DishMove {
    id: i64,
    name: String,
    from_category_id: Option<i64>,
    group: String,
    category: String,
}

fn apply(c: &Connection, source: &Value, plan: &Plan) -> Result<Value> {
    if raw(c)? != *source {
        return Err(fail("源数据已变化；请重新核对清单，未执行归组"));
    }
    let mut expected = source.clone();
    let dish_ids: BTreeSet<_> = plan.dishes.iter().map(|x| x.id).collect();
    let ingredient_ids: BTreeSet<_> = plan.ingredients.iter().map(|x| x.id).collect();
    if dish_ids.len() != plan.dishes.len()
        || ingredient_ids.len() != plan.ingredients.len()
        || dish_ids
            != source["dishes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x["id"].as_i64().unwrap())
                .collect()
        || ingredient_ids
            != source["ingredients"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x["id"].as_i64().unwrap())
                .collect()
    {
        return Err(fail("归组清单必须逐项覆盖全部记录且不得重复"));
    }
    for new in &plan.new_categories {
        let group: i64 = c.query_row(
            "SELECT id FROM dish_groups WHERE name=?1",
            [&new.group],
            |r| r.get(0),
        )?;
        c.execute("INSERT INTO categories(name,group_id,position) VALUES (?1,?2,(SELECT COALESCE(MAX(position),-1)+1 FROM categories WHERE group_id=?2))", params![new.name, group])?;
        let id = c.last_insert_rowid();
        let position: i64 =
            c.query_row("SELECT position FROM categories WHERE id=?1", [id], |r| {
                r.get(0)
            })?;
        expected["categories"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":id,"name":new.name,"group_id":group,"position":position}));
    }
    for item in &plan.ingredients {
        let target: Option<i64> = item
            .group
            .as_ref()
            .map(|name| {
                c.query_row(
                    "SELECT id FROM ingredient_groups WHERE name=?1",
                    [name],
                    |r| r.get(0),
                )
            })
            .transpose()?;
        let count = c.execute(
            "UPDATE ingredients SET group_id=?1 WHERE id=?2 AND name=?3 AND group_id IS ?4",
            params![target, item.id, item.name, item.from_group_id],
        )?;
        if count != 1 {
            return Err(fail(format!("食材与清单不一致：{}", item.name)));
        }
        expected["ingredients"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|x| x["id"] == item.id)
            .unwrap()["group_id"] = json!(target);
    }
    for item in &plan.dishes {
        let target: i64 = c.query_row("SELECT c.id FROM categories c JOIN dish_groups g ON g.id=c.group_id WHERE g.name=?1 AND c.name=?2",params![item.group,item.category],|r|r.get(0))?;
        let count = c.execute(
            "UPDATE dishes SET category_id=?1 WHERE id=?2 AND name=?3 AND category_id IS ?4",
            params![target, item.id, item.name, item.from_category_id],
        )?;
        if count != 1 {
            return Err(fail(format!("菜品与清单不一致：{}", item.name)));
        }
        expected["dishes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|x| x["id"] == item.id)
            .unwrap()["category_id"] = json!(target);
    }
    let expected = canonical(expected);
    if raw(c)? != expected {
        return Err(fail("检测到归属以外的数据变化，已回滚"));
    }
    if c.prepare("PRAGMA foreign_key_check")?
        .query([])?
        .next()?
        .is_some()
    {
        return Err(fail("外键检查失败"));
    }
    let integrity: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if integrity != "ok" {
        return Err(fail(integrity));
    }
    Ok(expected)
}
fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 4 {
        return Err("Usage: apply_grouping DATA_DIR SOURCE_JSON PLAN_JSON REPORT_DIR".into());
    }
    let root = PathBuf::from(&args[0]);
    let report = PathBuf::from(&args[3]);
    let source = canonical(serde_json::from_slice(&fs::read(&args[1])?)?);
    let plan: Plan = serde_json::from_slice(&fs::read(&args[2])?)?;
    if source["schemaVersion"] != 6 {
        return Err("This reviewed plan requires schema 6".into());
    }
    // Read-only preflight; opening the service must not migrate an unexpected live database.
    let read = Connection::open_with_flags(
        root.join("menu.sqlite3"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?;
    if raw(&read)? != source {
        return Err("源数据已变化，请重新生成归组清单".into());
    }
    drop(read);
    fs::create_dir_all(&report)?;
    let before_file = report.join("before-grouping.shmenu");
    let after_file = report.join("after-grouping.shmenu");
    if before_file.exists() || after_file.exists() {
        return Err("报告目录已包含备份，请使用新的目录".into());
    }
    let mut service = MenuService::open(&root)?;
    let before = service.snapshot()?;
    let ids: Vec<_> = before.dishes.iter().map(|d| d.id).collect();
    let summary_before = service.summarize(&ids)?.text;
    service.export_backup(&before_file)?;
    println!("BEFORE_BACKUP_READY {}", before_file.display());
    let mut db = Database::open(&root)?;
    let expected = db.write(|tx| apply(tx, &source, &plan))?;
    println!("GROUPING_COMMITTED");
    let after = service.snapshot()?;
    if service.summarize(&ids)?.text != summary_before {
        return Err("食材汇总不一致".into());
    }
    drop(db);
    drop(service);
    let mut service = MenuService::open(&root)?;
    if service.snapshot()? != after {
        return Err("重开持久化校验失败".into());
    }
    service.export_backup(&after_file)?;
    println!("AFTER_BACKUP_READY {}", after_file.display());
    let prepared = backup::prepare(&after_file)?;
    println!(
        "AFTER_BACKUP_VALIDATED {} images",
        prepared.preview().images
    );
    let restore_dir = tempfile::tempdir()?;
    let mut restored = MenuService::open(restore_dir.path())?;
    restored.restore_backup(&prepared, &prepared.preview().token)?;
    if restored.snapshot()? != after {
        return Err("备份恢复内容不一致".into());
    }
    let mut counts = BTreeMap::<String, usize>::new();
    for item in &plan.dishes {
        *counts
            .entry(format!("{}/{}", item.group, item.category))
            .or_default() += 1;
    }
    let mut ingredient_counts = BTreeMap::<String, usize>::new();
    for item in &plan.ingredients {
        *ingredient_counts
            .entry(item.group.clone().unwrap_or("未分组".into()))
            .or_default() += 1;
    }
    let moved_dishes = source["dishes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| {
            expected["dishes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["id"] == d["id"])
                .unwrap()["category_id"]
                != d["category_id"]
        })
        .count();
    let moved_ingredients = source["ingredients"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| {
            expected["ingredients"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["id"] == d["id"])
                .unwrap()["group_id"]
                != d["group_id"]
        })
        .count();
    let result = json!({"dishes":after.dishes.len(),"ingredients":after.ingredients.len(),"links":after.dish_ingredients.len(),"movedDishes":moved_dishes,"movedIngredients":moved_ingredients,"newCategories":plan.new_categories.len(),"dishCounts":counts,"ingredientCounts":ingredient_counts,"preservedContentAndImages":true,"summaryUnchanged":true,"persistenceVerified":true,"backupRestoreVerified":true,"beforeBackup":before_file,"afterBackup":after_file});
    fs::write(
        report.join("after-data.json"),
        serde_json::to_vec_pretty(&expected)?,
    )?;
    fs::write(
        report.join("report.json"),
        serde_json::to_vec_pretty(&result)?,
    )?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
