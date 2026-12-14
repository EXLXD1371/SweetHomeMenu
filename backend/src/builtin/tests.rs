use super::*;
use crate::{
    backup,
    records::MealEntry,
    service::{DishInput, RowInput},
};

fn subset() -> (Catalog, Groups) {
    let mut catalog: Catalog = serde_json::from_str(CATALOG).unwrap();
    catalog.dishes.truncate(2);
    (catalog, serde_json::from_str(GROUPS).unwrap())
}
fn picture(id: i64) -> Result<Vec<u8>> {
    Ok(std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../content/images/{id}.jpg")),
    )?)
}

#[test]
fn fresh_install_persists_and_deleted_presets_do_not_return() {
    let dir = tempfile::tempdir().unwrap();
    let (catalog, groups) = subset();
    let mut service = MenuService::open(dir.path()).unwrap();
    assert_eq!(
        service.install_catalog(&catalog, &groups, picture).unwrap(),
        2
    );
    let data = service.snapshot().unwrap();
    assert_eq!(data.dishes.len(), 2);
    for dish in &data.dishes {
        assert!(service
            .read_thumbnail(dish.image.as_deref().unwrap())
            .unwrap()
            .starts_with("data:image/jpeg;base64,"));
        assert!(service.read_image(dish.image.as_deref().unwrap()).is_ok());
        assert!(dish.category_id.is_some());
    }
    service.delete_dish(data.dishes[0].id).unwrap();
    let expected = service.snapshot().unwrap();
    drop(service);
    let mut reopened = MenuService::open(dir.path()).unwrap();
    assert_eq!(reopened.snapshot().unwrap(), expected);
    assert_eq!(
        reopened
            .install_builtin_catalog(Path::new("missing-source.exe"))
            .unwrap(),
        0
    );
    assert_eq!(reopened.snapshot().unwrap(), expected);
}

#[test]
fn installed_catalog_upgrades_only_known_details_and_retries_after_failure() {
    let dir = tempfile::tempdir().unwrap();
    let mut service = MenuService::open(dir.path()).unwrap();
    let mut catalog: Catalog = serde_json::from_str(CATALOG).unwrap();
    catalog.dishes.truncate(3);
    let groups = serde_json::from_str(GROUPS).unwrap();
    service.install_catalog(&catalog, &groups, picture).unwrap();
    let first = &images::CATALOG_ART[0];
    let second = &images::CATALOG_ART[1];
    let old = first.legacy_reference.unwrap();
    let shared = second.legacy_reference.unwrap();
    let custom = images::store_bytes(
        dir.path(),
        include_bytes!("../../../src-tauri/icons/icon.png"),
    )
    .unwrap();
    let ids: Vec<_> = service
        .snapshot()
        .unwrap()
        .dishes
        .iter()
        .map(|dish| dish.id)
        .collect();
    service
        .db
        .write(|tx| {
            tx.execute("DELETE FROM installed_catalogs WHERE name=?1", [DETAIL_KEY])?;
            tx.execute(
                "UPDATE dishes SET name='已改名', image_ref=?1 WHERE id=?2",
                params![old, ids[0]],
            )?;
            tx.execute(
                "UPDATE dishes SET image_ref=?1 WHERE id=?2",
                params![shared, ids[1]],
            )?;
            tx.execute(
                "UPDATE dishes SET image_ref=?1 WHERE id=?2",
                params![custom, ids[2]],
            )?;
            tx.execute("UPDATE ingredients SET image_ref=?1 WHERE id=1", [shared])?;
            Ok(())
        })
        .unwrap();
    // Stand-ins for old files. Upgrading only needs the database digests.
    std::fs::write(dir.path().join(old), b"old").unwrap();
    std::fs::write(dir.path().join(shared), b"shared").unwrap();
    let mut expected = service.snapshot().unwrap();
    assert!(service
        .install_catalog(&catalog, &groups, |id| {
            if id == second.id {
                picture(first.id)
            } else {
                picture(id)
            }
        })
        .is_err());
    assert_eq!(service.snapshot().unwrap(), expected);
    assert!(dir.path().join(old).exists());
    for dish in &mut expected.dishes {
        if dish.id == ids[0] {
            dish.image = Some(first.reference.into());
        }
        if dish.id == ids[1] {
            dish.image = Some(second.reference.into());
        }
    }
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../content/images");
    assert_eq!(service.install_builtin_catalog(&source).unwrap(), 0);
    assert_eq!(service.snapshot().unwrap(), expected);
    assert!(!dir.path().join(old).exists());
    assert!(dir.path().join(shared).exists());
    assert!(dir.path().join(custom).exists());
    assert_eq!(
        service
            .install_builtin_catalog(Path::new("missing.exe"))
            .unwrap(),
        0
    );
}

#[test]
fn missing_or_corrupt_resources_roll_back_then_retry_succeeds() {
    let dir = tempfile::tempdir().unwrap();
    let (catalog, groups) = subset();
    let mut service = MenuService::open(dir.path()).unwrap();
    let before = service.snapshot().unwrap();
    let fail_id = catalog.dishes[1].id;
    assert!(service
        .install_catalog(&catalog, &groups, |id| if id == fail_id {
            Ok(vec![1, 2, 3])
        } else {
            picture(id)
        })
        .is_err());
    assert_eq!(service.snapshot().unwrap(), before);
    assert_eq!(
        service
            .db
            .connection
            .query_row("SELECT COUNT(*) FROM installed_catalogs", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        service.install_catalog(&catalog, &groups, picture).unwrap(),
        2
    );
}

#[test]
fn existing_recipes_history_and_units_are_preserved() {
    let dir = tempfile::tempdir().unwrap();
    let (catalog, groups) = subset();
    let mut service = MenuService::open(dir.path()).unwrap();
    let first = &catalog.dishes[0];
    let existing_id = service
        .save_dish(DishInput {
            id: None,
            fruit: Some(false),
            name: first.name.clone(),
            image: None,
            cooking: 5,
            preparation: 5,
            minutes: Some(999),
            category_id: Some(1),
            allow_duplicate: false,
            rows: vec![RowInput {
                ingredient_id: 1,
                quantity: Some("9".into()),
                note: Some("自己的配方".into()),
                optional: false,
            }],
        })
        .unwrap();
    service
        .save_meal_record(
            "2026-11-30",
            &[MealEntry {
                id: None,
                dish_id: Some(existing_id),
            }],
        )
        .unwrap();
    service
        .db
        .write(|tx| {
            tx.execute("UPDATE ingredients SET unit='小勺' WHERE name='盐'", [])?;
            Ok(())
        })
        .unwrap();
    let before = service.snapshot().unwrap();
    assert_eq!(
        service.install_catalog(&catalog, &groups, picture).unwrap(),
        1
    );
    let after = service.snapshot().unwrap();
    assert_eq!(
        before.dishes[0],
        *after.dishes.iter().find(|d| d.id == existing_id).unwrap()
    );
    assert_eq!(before.meal_records, after.meal_records);
    assert_eq!(
        before.dish_ingredients[0],
        *after
            .dish_ingredients
            .iter()
            .find(|r| r.dish_id == existing_id)
            .unwrap()
    );
    for old in &before.ingredients {
        assert_eq!(
            old,
            after.ingredients.iter().find(|i| i.id == old.id).unwrap()
        );
    }
}

#[test]
fn restoring_a_chosen_backup_does_not_repopulate_the_catalog() {
    let dir = tempfile::tempdir().unwrap();
    let mut source = MenuService::open(dir.path().join("source")).unwrap();
    let backup_file = dir.path().join("empty.shmenu");
    source.export_backup(&backup_file).unwrap();
    let prepared = backup::prepare(&backup_file).unwrap();
    let mut destination = MenuService::open(dir.path().join("destination")).unwrap();
    destination
        .restore_backup(&prepared, &prepared.preview().token)
        .unwrap();
    assert_eq!(
        destination
            .install_builtin_catalog(Path::new("missing.exe"))
            .unwrap(),
        0
    );
    assert_eq!(destination.snapshot().unwrap(), source.snapshot().unwrap());
}

#[test]
fn fruit_only_installation_receives_other_dishes_without_changing_fruit() {
    let dir = tempfile::tempdir().unwrap();
    let (catalog, groups) = subset();
    let mut service = MenuService::open(dir.path()).unwrap();
    service.install_fruit_catalog().unwrap();
    let before = service.snapshot().unwrap();
    assert_eq!(before.dishes.len(), 32);
    assert_eq!(
        service.install_catalog(&catalog, &groups, picture).unwrap(),
        2
    );
    let after = service.snapshot().unwrap();
    assert_eq!(after.dishes.len(), 34);
    for old in before.dishes {
        assert_eq!(&old, after.dishes.iter().find(|d| d.id == old.id).unwrap());
    }
    for old in before.ingredients {
        assert_eq!(
            &old,
            after.ingredients.iter().find(|i| i.id == old.id).unwrap()
        );
    }
}
