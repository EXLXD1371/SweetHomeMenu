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
    servings: Option<u32>,
    ingredients: Vec<IngredientSpec>,
    dishes: Vec<DishSpec>,
    #[serde(default)]
    image_updates: Vec<ImageUpdate>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ImageUpdate {
    name: String,
    image: String,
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
    name: String,
    image: String,
    category: String,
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
    note: String,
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
    if catalog.servings.is_some_and(|servings| servings != 2) {
        return Err("Expected two servings or null for unspecified source portions".into());
    }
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
    let mut images = Vec::new();
    for dish in &catalog.dishes {
        if !dish_names.insert(&dish.name) {
            return Err(format!("Duplicate dish: {}", dish.name).into());
        }
        for row in &dish.rows {
            if !names.contains(&row.name) {
                return Err(format!("Missing ingredient: {}", row.name).into());
            }
        }
        let bytes = fs::read(catalog_path.parent().unwrap().join(&dish.image))?;
        images.push(format!("data:image/png;base64,{}", STANDARD.encode(bytes)));
    }
    let mut update_images = Vec::new();
    let mut update_names = BTreeSet::new();
    for update in &catalog.image_updates {
        if !update_names.insert(&update.name) || dish_names.contains(&update.name) {
            return Err(format!("Conflicting image update: {}", update.name).into());
        }
        if before
            .dishes
            .iter()
            .filter(|d| d.name == update.name)
            .count()
            != 1
        {
            return Err(format!(
                "Image update requires exactly one existing dish: {}",
                update.name
            )
            .into());
        }
        let bytes = fs::read(catalog_path.parent().unwrap().join(&update.image))?;
        update_images.push(format!("data:image/png;base64,{}", STANDARD.encode(bytes)));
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
        let category_id =
            if let Some(category) = categories.iter().find(|c| c.name == dish.category) {
                category.id
            } else {
                let id = service.save_category(None, &dish.category)?;
                categories = service.snapshot()?.categories;
                id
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
                note: Some(row.note.clone()),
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
            category_id: Some(category_id),
            rows,
            allow_duplicate: false,
        })?;
        added_dishes.push(dish.name.clone());
    }
    let mut updated_images = Vec::new();
    for (update, image) in catalog.image_updates.iter().zip(update_images) {
        let dish = before
            .dishes
            .iter()
            .find(|d| d.name == update.name)
            .unwrap();
        service.save_dish(DishInput {
            id: Some(dish.id),
            name: dish.name.clone(),
            image: Some(image),
            cooking: dish.cooking,
            preparation: dish.preparation,
            minutes: dish.minutes,
            category_id: dish.category_id,
            rows: before
                .dish_ingredients
                .iter()
                .filter(|r| r.dish_id == dish.id)
                .map(|r| RowInput {
                    ingredient_id: r.ingredient_id,
                    quantity: r.quantity.clone(),
                    note: r.note.clone(),
                    optional: r.optional,
                })
                .collect(),
            allow_duplicate: false,
        })?;
        updated_images.push(dish.name.clone());
    }
    // Reopen to verify persistence, every referenced image, and all prior records.
    drop(service);
    let mut service = MenuService::open(&data_dir)?;
    let after = service.snapshot()?;
    for old in &before.dishes {
        let mut expected = old.clone();
        if updated_images.contains(&old.name) {
            expected.image = after
                .dishes
                .iter()
                .find(|d| d.id == old.id)
                .unwrap()
                .image
                .clone();
            assert!(expected.image.is_some(), "Requested image is missing");
        }
        assert!(
            after.dishes.contains(&expected),
            "Existing dish changed beyond requested image"
        );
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
    let report = serde_json::json!({ "addedDishes": added_dishes, "addedIngredients": added_ingredients, "skippedDishes": skipped_dishes, "updatedImages": updated_images, "totalDishes": after.dishes.len(), "totalIngredients": after.ingredients.len(), "beforeBackup": before_path, "afterBackup": after_path, "verified": ["existing records preserved except requested images", "reopen persistence", "image references", "summary", "backup restore round trip"] });
    fs::write(
        report_dir.join("import-report.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
