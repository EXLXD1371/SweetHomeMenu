use super::*;
use crate::quantity::{Quantity, MAX_SCALED};
use std::sync::atomic::{AtomicU64, Ordering};

struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        Self(std::env::temp_dir().join(format!(
            "sweethome-db-{}-{stamp}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        )))
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn count(db: &Database, table: &str) -> i64 {
    db.connection
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}
fn add_dish(db: &mut Database) {
    db.write(|tx| {
        tx.execute("INSERT INTO dishes (id, name, category_id) VALUES (1, '测试菜', 1)", [])?;
        tx.execute("INSERT INTO dish_ingredients (dish_id, ingredient_id, quantity_micros) VALUES (1, 1, 100000)", [])?;
        Ok(())
    }).unwrap();
}

#[test]
fn initialization_and_reopening_preserve_user_changes() {
    let dir = Directory::new();
    {
        let mut db = Database::open(&dir.0).unwrap();
        assert_eq!(db.status().unwrap().schema_version, SCHEMA_VERSION);
        assert_eq!(count(&db, "categories"), 21);
        assert_eq!(count(&db, "dish_groups"), 5);
        assert_eq!(count(&db, "ingredients"), 20);
        assert_eq!(count(&db, "ingredient_aliases"), 4);
        assert_eq!(count(&db, "dishes"), 0);
        assert!(dir.0.join("images").is_dir());
        add_dish(&mut db);
        db.write(|tx| {
            tx.execute("UPDATE ingredients SET name = '小番茄' WHERE id = 1", [])?;
            tx.execute("DELETE FROM ingredients WHERE name = '面粉'", [])?;
            tx.execute("DELETE FROM categories WHERE id = 3", [])?;
            Ok(())
        })
        .unwrap();
    }
    let db = Database::open(&dir.0).unwrap();
    assert_eq!(count(&db, "ingredients"), 19);
    assert_eq!(count(&db, "categories"), 20);
    assert_eq!(count(&db, "dishes"), 1);
    let name: String = db
        .connection
        .query_row("SELECT name FROM ingredients WHERE id = 1", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(name, "小番茄");
}

#[test]
fn reference_protection_and_deletion_actions() {
    let dir = Directory::new();
    let mut db = Database::open(&dir.0).unwrap();
    add_dish(&mut db);
    for sql in [
        "DELETE FROM ingredients WHERE id = 1",
        "UPDATE ingredients SET unit = '克' WHERE id = 1",
        "INSERT INTO dish_ingredients VALUES (1, 9999, NULL, NULL, 0)",
        "INSERT INTO dish_ingredients VALUES (9999, 1, NULL, NULL, 0)",
        "INSERT INTO dish_ingredients VALUES (1, 1, NULL, NULL, 0)",
        "UPDATE dishes SET category_id = 9999 WHERE id = 1",
    ] {
        assert!(
            db.write(|tx| {
                tx.execute(sql, [])?;
                Ok(())
            })
            .is_err(),
            "{sql}"
        );
    }
    db.write(|tx| {
        tx.execute("UPDATE ingredients SET unit = '克' WHERE id = 2", [])?;
        tx.execute("DELETE FROM categories WHERE id = 1", [])?;
        Ok(())
    })
    .unwrap();
    let category: Option<i64> = db
        .connection
        .query_row("SELECT category_id FROM dishes", [], |r| r.get(0))
        .unwrap();
    assert_eq!(category, None);
    db.write(|tx| {
        tx.execute("DELETE FROM dishes WHERE id = 1", [])?;
        Ok(())
    })
    .unwrap();
    assert_eq!(count(&db, "dish_ingredients"), 0);
    assert_eq!(count(&db, "ingredients"), 20);
    db.write(|tx| {
        tx.execute("DELETE FROM ingredients WHERE id = 1", [])?;
        Ok(())
    })
    .unwrap();
    assert_eq!(count(&db, "ingredient_aliases"), 3);
}

#[test]
fn names_and_aliases_share_case_insensitive_namespace_on_insert_and_update() {
    let dir = Directory::new();
    let mut db = Database::open(&dir.0).unwrap();
    db.write(|tx| {
        tx.execute(
            "INSERT INTO ingredients (name, unit) VALUES ('Pepper', '克')",
            [],
        )?;
        tx.execute(
            "INSERT INTO ingredient_aliases (ingredient_id, name) VALUES (1, 'Tomato')",
            [],
        )?;
        Ok(())
    })
    .unwrap();
    for sql in [
        "INSERT INTO ingredients (name, unit) VALUES ('pepper', '个')",
        "INSERT INTO ingredients (name, unit) VALUES ('TOMATO', '个')",
        "INSERT INTO ingredient_aliases (ingredient_id, name) VALUES (2, 'PEPPER')",
        "INSERT INTO ingredient_aliases (ingredient_id, name) VALUES (2, 'tomato')",
        "INSERT INTO ingredient_aliases (ingredient_id, name) VALUES (1, '番茄')",
        "UPDATE ingredients SET name = 'tomato' WHERE id = 2",
        "UPDATE ingredient_aliases SET name = 'pepper' WHERE name = 'Tomato'",
        "UPDATE ingredients SET name = '  ' WHERE id = 2",
        "UPDATE ingredients SET unit = char(9) || '克' WHERE id = 2",
        "UPDATE ingredients SET name = '鸡蛋' || char(12288) WHERE id = 2",
    ] {
        assert!(
            db.write(|tx| {
                tx.execute(sql, [])?;
                Ok(())
            })
            .is_err(),
            "{sql}"
        );
    }
}

#[test]
fn fields_and_exact_quantity_constraints() {
    let dir = Directory::new();
    let mut db = Database::open(&dir.0).unwrap();
    add_dish(&mut db);
    for sql in [
        "UPDATE dishes SET cooking_difficulty = 0",
        "UPDATE dishes SET preparation_difficulty = 6",
        "UPDATE dishes SET estimated_minutes = 0",
        "UPDATE dishes SET estimated_minutes = 1.5",
        "UPDATE dish_ingredients SET quantity_micros = 0",
        "UPDATE dish_ingredients SET quantity_micros = -1",
        "UPDATE dish_ingredients SET quantity_micros = 1.5",
        "UPDATE dish_ingredients SET quantity_micros = 1000000000000000001",
        "UPDATE dish_ingredients SET optional = 2",
        "UPDATE ingredients SET image_ref = 'C:/temp/a.png'",
        "UPDATE dishes SET image_ref = 'images/../a.png'",
        "UPDATE dishes SET image_ref = 'images\\a.png'",
        "UPDATE dishes SET image_ref = '/images/a.png'",
    ] {
        assert!(
            db.write(|tx| {
                tx.execute(sql, [])?;
                Ok(())
            })
            .is_err(),
            "{sql}"
        );
    }
    db.write(|tx| {
        tx.execute("UPDATE dishes SET image_ref = 'images/hash.png', estimated_minutes = NULL", [])?;
        tx.execute("UPDATE dish_ingredients SET quantity_micros = NULL, note = '适量', optional = 1", [])?;
        tx.execute("INSERT INTO dishes (id, name) VALUES (2, '测试菜')", [])?; // duplicate dish names allowed
        tx.execute("INSERT INTO dish_ingredients (dish_id, ingredient_id, quantity_micros) VALUES (2, 1, ?1)", [MAX_SCALED])?;
        Ok(())
    }).unwrap();
}

#[test]
fn transaction_failures_leave_no_partial_changes_or_empty_dishes() {
    let dir = Directory::new();
    let mut db = Database::open(&dir.0).unwrap();
    assert!(matches!(
        db.write(|tx| {
            tx.execute("INSERT INTO dishes (name) VALUES ('空菜品')", [])?;
            Ok(())
        }),
        Err(Error::DishWithoutIngredients(_))
    ));
    assert_eq!(count(&db, "dishes"), 0);
    add_dish(&mut db);
    assert!(db
        .write(|tx| {
            tx.execute("UPDATE dishes SET name = '不应保存'", [])?;
            tx.execute(
                "INSERT INTO dish_ingredients VALUES (1, 9999, NULL, NULL, 0)",
                [],
            )?;
            Ok(())
        })
        .is_err());
    assert!(db
        .write(|tx| {
            tx.execute("DELETE FROM dish_ingredients", [])?;
            Ok(())
        })
        .is_err());
    assert_eq!(count(&db, "dish_ingredients"), 1);
    let name: String = db
        .connection
        .query_row("SELECT name FROM dishes", [], |r| r.get(0))
        .unwrap();
    assert_eq!(name, "测试菜");
    // Replacing the complete ingredient collection is legal inside one transaction.
    db.write(|tx| {
        tx.execute("DELETE FROM dish_ingredients", [])?;
        tx.execute(
            "INSERT INTO dish_ingredients VALUES (1, 2, NULL, NULL, 0)",
            [],
        )?;
        Ok(())
    })
    .unwrap();
}

#[test]
fn migration_upgrades_existing_data_and_rolls_back_failures() {
    let mut connection = Connection::open_in_memory().unwrap();
    configure(&connection).unwrap();
    migrate(&mut connection, &MIGRATIONS[..1]).unwrap();
    connection
        .execute(
            "INSERT INTO ingredients (id, name, unit) VALUES (100, '自定义', '盒')",
            [],
        )
        .unwrap();
    migrate(&mut connection, MIGRATIONS).unwrap();
    assert_eq!(
        connection
            .query_row("SELECT name FROM ingredients WHERE id = 100", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap(),
        "自定义"
    );
    let mut broken = MIGRATIONS.to_vec();
    broken.push("CREATE TABLE should_rollback (id INTEGER); INSERT INTO missing_table VALUES (1);");
    assert!(migrate(&mut connection, &broken).is_err());
    assert_eq!(
        connection
            .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        SCHEMA_VERSION
    );
    assert_eq!(
        connection
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE name = 'should_rollback'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        0
    );
}

#[test]
fn groups_migration_preserves_existing_ids_quantities_images_and_custom_categories() {
    let dir = Directory::new();
    fs::create_dir_all(&dir.0).unwrap();
    let mut c = Connection::open(dir.0.join(DATABASE_FILENAME)).unwrap();
    configure(&c).unwrap();
    migrate(&mut c, &MIGRATIONS[..5]).unwrap();
    c.execute_batch("INSERT INTO categories(id,name) VALUES (99,'自定义大组'); INSERT INTO ingredients(id,name,unit,image_ref) VALUES (99,'特殊水果','盒','images/fruit.png'); INSERT INTO dishes(id,name,image_ref,category_id) VALUES (99,'旧菜','images/dish.png',99),(100,'特殊水果',NULL,5); INSERT INTO dish_ingredients VALUES (99,1,123456,'适量',1),(100,99,2000000,'两盒',0);").unwrap();
    drop(c);
    let mut db = Database::open(&dir.0).unwrap();
    let data = crate::service::snapshot(&db.connection).unwrap();
    assert!(data
        .dish_groups
        .iter()
        .any(|g| g.id == 99 && g.name == "自定义大组"));
    assert!(data
        .categories
        .iter()
        .any(|g| g.id == 99 && g.group_id == 99 && g.name == "未细分"));
    assert!(data
        .dishes
        .iter()
        .any(|d| d.id == 99 && d.image.as_deref() == Some("images/dish.png") && !d.fruit));
    assert!(data.dishes.iter().any(|d| d.id == 100 && d.fruit));
    assert!(data
        .dish_ingredients
        .iter()
        .any(|r| r.dish_id == 99 && r.quantity.as_deref() == Some("0.123456") && r.optional));
    assert!(data
        .dish_ingredients
        .iter()
        .any(|r| r.dish_id == 100 && r.quantity.as_deref() == Some("2")));
    assert!(data
        .ingredients
        .iter()
        .any(|i| i.id == 99 && i.unit == "盒" && i.group_id.is_none()));
    assert!(db
        .write(|tx| {
            tx.execute("UPDATE ingredients SET unit='克' WHERE id=99", [])?;
            Ok(())
        })
        .is_err());
    drop(db);
    assert_eq!(
        data,
        crate::service::snapshot(&Database::open(&dir.0).unwrap().connection).unwrap()
    );
}

#[test]
fn meal_records_migration_preserves_version_six_catalog_and_enforces_constraints() {
    let dir = Directory::new();
    fs::create_dir_all(&dir.0).unwrap();
    let mut c = Connection::open(dir.0.join(DATABASE_FILENAME)).unwrap();
    configure(&c).unwrap();
    migrate(&mut c, &MIGRATIONS[..6]).unwrap();
    c.execute_batch("INSERT INTO dishes(id,name,image_ref,category_id) VALUES (99,'旧菜','images/dish.png',1); INSERT INTO dish_ingredients VALUES (99,1,123456,'适量',1);").unwrap();
    drop(c);
    let mut db = Database::open(&dir.0).unwrap();
    let data = crate::service::snapshot(&db.connection).unwrap();
    assert_eq!(data.dishes[0].id, 99);
    assert_eq!(data.dishes[0].image.as_deref(), Some("images/dish.png"));
    assert_eq!(
        data.dish_ingredients[0].quantity.as_deref(),
        Some("0.123456")
    );
    assert!(data.meal_records.is_empty());
    for sql in [
        "INSERT INTO meal_records(date,dish_id,name,position) VALUES ('2026-02-29',99,'旧菜',0)",
        "INSERT INTO meal_records(date,dish_id,name,position) VALUES ('2026-11-30',100,'不存在',0)",
        "INSERT INTO meal_records(date,dish_id,name,position) VALUES ('2026-11-30',99,'',0)",
    ] {
        assert!(db
            .write(|tx| {
                tx.execute_batch(sql)?;
                Ok(())
            })
            .is_err());
    }
    db.write(|tx| { tx.execute_batch("INSERT INTO meal_records(date,dish_id,name,position) VALUES ('2026-11-30',99,'旧菜',0)")?; Ok(()) }).unwrap();
    assert!(db.write(|tx| { tx.execute_batch("INSERT INTO meal_records(date,dish_id,name,position) VALUES ('2026-11-30',99,'旧菜',1)")?; Ok(()) }).is_err());
    drop(db);
    assert_eq!(
        crate::service::snapshot(&Database::open(&dir.0).unwrap().connection)
            .unwrap()
            .meal_records
            .len(),
        1
    );
}

#[test]
fn refuses_newer_or_foreign_database_without_overwriting_it() {
    let dir = Directory::new();
    let db = Database::open(&dir.0).unwrap();
    db.connection
        .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    drop(db);
    let before = fs::read(dir.0.join(DATABASE_FILENAME)).unwrap();
    assert!(matches!(
        Database::open(&dir.0),
        Err(Error::UnsupportedVersion(_))
    ));
    assert_eq!(before, fs::read(dir.0.join(DATABASE_FILENAME)).unwrap());
    let other = Directory::new();
    fs::create_dir_all(&other.0).unwrap();
    let c = Connection::open(other.0.join(DATABASE_FILENAME)).unwrap();
    c.execute("CREATE TABLE legacy_data (name TEXT)", [])
        .unwrap();
    drop(c);
    let before = fs::read(other.0.join(DATABASE_FILENAME)).unwrap();
    assert!(matches!(
        Database::open(&other.0),
        Err(Error::ForeignDatabase)
    ));
    assert_eq!(before, fs::read(other.0.join(DATABASE_FILENAME)).unwrap());
}

#[test]
fn invalid_files_and_broken_references_are_rejected() {
    let dir = Directory::new();
    fs::create_dir_all(&dir.0).unwrap();
    fs::write(dir.0.join(DATABASE_FILENAME), b"not a database").unwrap();
    assert!(Database::open(&dir.0).is_err());
    assert_eq!(
        fs::read(dir.0.join(DATABASE_FILENAME)).unwrap(),
        b"not a database"
    );
    let other = Directory::new();
    let mut db = Database::open(&other.0).unwrap();
    add_dish(&mut db);
    db.connection
        .pragma_update(None, "foreign_keys", false)
        .unwrap();
    db.connection
        .execute("UPDATE dish_ingredients SET ingredient_id = 9999", [])
        .unwrap();
    drop(db);
    assert!(matches!(Database::open(&other.0), Err(Error::Integrity(_))));
}

#[test]
fn concurrent_initialization_seeds_once_and_enables_foreign_keys_on_each_connection() {
    let dir = Directory::new();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let path = dir.0.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                barrier.wait();
                let db = Database::open(path).unwrap();
                assert_eq!(count(&db, "ingredients"), 20);
                assert_eq!(
                    db.connection
                        .pragma_query_value(None, "foreign_keys", |r| r.get::<_, i64>(0))
                        .unwrap(),
                    1
                );
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap();
    }
    let db = Database::open(&dir.0).unwrap();
    assert_eq!(count(&db, "categories"), 21);
}

#[test]
fn decimal_conversion_is_exact_and_bounded() {
    for (input, scaled, output) in [
        ("0.000001", 1, "0.000001"),
        ("1.230000", 1_230_000, "1.23"),
        (" 2 ", 2_000_000, "2"),
        ("1000000000000", MAX_SCALED, "1000000000000"),
    ] {
        let q: Quantity = input.parse().unwrap();
        assert_eq!(q.scaled(), scaled);
        assert_eq!(q.to_string(), output);
    }
    for invalid in [
        "",
        "0",
        "-1",
        "NaN",
        "1e2",
        "1.",
        ".1",
        "0.0000001",
        "1000000000000.000001",
        "99999999999999999999",
    ] {
        assert!(invalid.parse::<Quantity>().is_err(), "{invalid}");
    }
    let a: Quantity = "0.1".parse().unwrap();
    let b: Quantity = "0.2".parse().unwrap();
    assert_eq!(a.checked_add(b).unwrap().to_string(), "0.3");
    assert!(Quantity::from_scaled(MAX_SCALED)
        .unwrap()
        .checked_add(a)
        .is_err());
}
