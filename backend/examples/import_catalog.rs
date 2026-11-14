//! One-off, additive catalog import through the same business service as Tauri.
//! Usage: import_catalog DATA_DIR CATALOG_JSON REPORT_DIR
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use std::{collections::BTreeSet, fs, path::PathBuf};
use sweethome_core::{
    backup,
    service::{DishInput, IngredientInput, MenuService, RowInput},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Catalog {
    ingredients: Vec<IngredientSpec>,
    dishes: Vec<DishSpec>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IngredientSpec {
    name: String,
    unit: String,
    note: Option<String>,
    aliases: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DishSpec {
    id: i64,
    name: String,
    category: Option<String>,
    minutes: Option<i64>,
    cooking: i64,
    preparation: i64,
    rows: Vec<Amount>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Amount {
    name: String,
    quantity: Option<String>,
    note: Option<String>,
    optional: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 3 {
        return Err("Usage: import_catalog DATA_DIR CATALOG_JSON REPORT_DIR".into());
    }
    let data_dir = PathBuf::from(&args[0]);
    let catalog_path = PathBuf::from(&args[1]);
    let report_dir = PathBuf::from(&args[2]);
    let catalog: Catalog = serde_json::from_slice(&fs::read(&catalog_path)?)?;
    let mut service = MenuService::open(&data_dir)?;
    let before = service.snapshot()?;
    // Resolve names and aliases without changing the user's existing ingredient units.
    let mut names = BTreeSet::new();
    for spec in &catalog.ingredients {
        if !names.insert(&spec.name) {
            return Err(format!("Duplicate ingredient: {}", spec.name).into());
        }
        if let Some(existing) = before
            .ingredients
            .iter()
            .find(|i| i.name == spec.name || i.aliases.contains(&spec.name))
        {
            if existing.unit != spec.unit {
                return Err(format!(
                    "Unit mismatch for {}: {} / {}",
                    spec.name, existing.unit, spec.unit
                )
                .into());
            }
        }
    }
    let mut dish_names = BTreeSet::new();
    let mut dish_ids = BTreeSet::new();
    let mut images = Vec::new();
    for dish in &catalog.dishes {
        if dish.id <= 0 || !dish_ids.insert(dish.id) {
            return Err(format!("Invalid or duplicate catalog dish ID: {}", dish.id).into());
        }
        if !dish_names.insert(&dish.name) {
            return Err(format!("Duplicate dish: {}", dish.name).into());
        }
        for row in &dish.rows {
            if !names.contains(&row.name) {
                return Err(format!("Missing ingredient: {}", row.name).into());
            }
        }
        let bytes = fs::read(
            catalog_path
                .parent()
                .unwrap()
                .join(format!("images/{}.png", dish.id)),
        )?;
        images.push(format!("data:image/png;base64,{}", STANDARD.encode(bytes)));
    }
    fs::create_dir_all(&report_dir)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis();
    let before_path = report_dir.join(format!("before-catalog-{stamp}.shmenu"));
    service.export_backup(&before_path)?;
    backup::prepare(&before_path)?;
    let mut added_ingredients = Vec::new();
    for spec in &catalog.ingredients {
        if !before
            .ingredients
            .iter()
            .any(|i| i.name == spec.name || i.aliases.contains(&spec.name))
        {
            service.save_ingredient(IngredientInput {
                id: None,
                name: spec.name.clone(),
                unit: spec.unit.clone(),
                image: None,
                note: spec.note.clone(),
                aliases: spec.aliases.clone(),
            })?;
            added_ingredients.push(spec.name.clone());
        }
    }
    let ingredients = service.snapshot()?.ingredients;
    let mut categories = before.categories.clone();
    let mut added_dishes = Vec::new();
    let mut skipped_dishes = Vec::new();
    for (dish, image) in catalog.dishes.iter().zip(images) {
        if before.dishes.iter().any(|d| d.name == dish.name) {
            skipped_dishes.push(dish.name.clone());
            continue;
        }
        let category_id = if let Some(name) = &dish.category {
            Some(
                if let Some(category) = categories.iter().find(|c| &c.name == name) {
                    category.id
                } else {
                    let id = service.save_category(None, name)?;
                    categories = service.snapshot()?.categories;
                    id
                },
            )
        } else {
            None
        };
        let rows = dish
            .rows
            .iter()
            .map(|row| RowInput {
                ingredient_id: ingredients
                    .iter()
                    .find(|i| i.name == row.name || i.aliases.contains(&row.name))
                    .unwrap()
                    .id,
                quantity: row.quantity.clone(),
                note: row.note.clone(),
                optional: row.optional,
            })
            .collect();
        service.save_dish(DishInput {
            id: None,
            name: dish.name.clone(),
            image: Some(image),
            cooking: dish.cooking,
            preparation: dish.preparation,
            minutes: dish.minutes,
            category_id,
            rows,
            allow_duplicate: false,
        })?;
        added_dishes.push(dish.name.clone());
    }
    // Reopen to verify persistence, every referenced image, and all prior records.
    drop(service);
    let mut service = MenuService::open(&data_dir)?;
    let after = service.snapshot()?;
    for old in &before.dishes {
        assert!(after.dishes.contains(old), "Existing dish changed");
    }
    for old in &before.ingredients {
        assert!(
            after.ingredients.contains(old),
            "Existing ingredient changed"
        );
    }
    for old in &before.dish_ingredients {
        assert!(
            after.dish_ingredients.contains(old),
            "Existing link changed"
        );
    }
    for dish in &after.dishes {
        if let Some(image) = &dish.image {
            service.read_image(image)?;
        }
    }
    let ids: Vec<_> = after
        .dishes
        .iter()
        .filter(|d| added_dishes.contains(&d.name))
        .map(|d| d.id)
        .collect();
    if !ids.is_empty() {
        fs::write(
            report_dir.join("added-dishes-summary.txt"),
            service.summarize(&ids)?.text,
        )?;
    }
    let after_path = report_dir.join(format!("after-catalog-{stamp}.shmenu"));
    service.export_backup(&after_path)?;
    let prepared = backup::prepare(&after_path)?;
    let restored_dir = tempfile::tempdir()?;
    let mut restored = MenuService::open(restored_dir.path())?;
    restored.restore_backup(&prepared, &prepared.preview().token)?;
    assert_eq!(
        after,
        restored.snapshot()?,
        "Backup round trip changed data"
    );
    for dish in &after.dishes {
        if let Some(image) = &dish.image {
            restored.read_image(image)?;
        }
    }
    // Catalog IDs identify bundled images, never an existing device's database rows.
    let dish_mapping: Vec<_> = catalog.dishes.iter().map(|dish| {
        let database_ids: Vec<_> = after.dishes.iter().filter(|d| d.name == dish.name).map(|d| d.id).collect();
        serde_json::json!({"catalogId": dish.id, "name": dish.name, "databaseIds": database_ids})
    }).collect();
    let report = serde_json::json!({ "addedDishes": added_dishes, "addedIngredients": added_ingredients, "skippedDishes": skipped_dishes, "dishMapping": dish_mapping, "totalDishes": after.dishes.len(), "totalIngredients": after.ingredients.len(), "beforeBackup": before_path, "afterBackup": after_path, "verified": ["existing records preserved", "reopen persistence", "image references", "summary", "backup restore round trip"] });
    fs::write(
        report_dir.join("import-report.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
