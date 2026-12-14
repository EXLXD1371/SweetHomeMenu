use super::*;
use crate::service::{DishInput, RowInput};
use base64::{engine::general_purpose::STANDARD, Engine};

fn image_data(bytes: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(bytes))
}

#[test]
fn high_resolution_catalog_budget_accepts_large_totals_but_rejects_overflow() {
    assert_eq!(checked_total(512 * 1024 * 1024, 1).unwrap(), 536_870_913);
    assert_eq!(
        checked_total(3 * 1024 * 1024 * 1024, 1024 * 1024 * 1024).unwrap(),
        MAX_TOTAL
    );
    assert!(checked_total(MAX_TOTAL, 1).is_err());
    assert!(checked_total(0, MAX_TOTAL + 1).is_err());
    assert!(checked_total(u64::MAX, 1).is_err());
}
fn add_dish(s: &mut MenuService) {
    s.save_dish(DishInput {
        fruit: None,
        id: None,
        name: "备份菜".into(),
        image: Some(image_data(include_bytes!(
            "../../../src-tauri/icons/icon.png"
        ))),
        cooking: 3,
        preparation: 2,
        minutes: Some(20),
        category_id: None,
        rows: vec![RowInput {
            ingredient_id: 1,
            quantity: Some("0.123456".into()),
            note: Some("适量".into()),
            optional: true,
        }],
        allow_duplicate: false,
    })
    .unwrap();
}
#[test]
fn full_backup_restores_data_images_and_saves_recovery_snapshot() {
    let source = tempfile::tempdir().unwrap();
    let target = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let mut s = MenuService::open(source.path()).unwrap();
    add_dish(&mut s);
    let group = s
        .save_group(crate::management::Entity::DishGroup, None, "备份大组")
        .unwrap();
    let child = s.save_subcategory(None, "备份子分类", group).unwrap();
    let preview = s
        .preview_management(crate::management::Operation {
            entity: crate::management::Entity::Dish,
            action: crate::management::Action::Move,
            ids: vec![s.snapshot().unwrap().dishes[0].id],
            target_id: Some(child),
            merge_matching: false,
        })
        .unwrap();
    s.execute_management(preview).unwrap();
    let preview = s
        .preview_management(crate::management::Operation {
            entity: crate::management::Entity::Ingredient,
            action: crate::management::Action::Move,
            ids: vec![1],
            target_id: Some(4),
            merge_matching: false,
        })
        .unwrap();
    s.execute_management(preview).unwrap();
    let original = s.snapshot().unwrap();
    let file = out.path().join("menu.shmenu");
    s.export_backup(&file).unwrap();
    let prepared = prepare(&file).unwrap();
    assert_eq!(prepared.preview().images, 1);
    let mut t = MenuService::open(target.path()).unwrap();
    t.save_category(None, "恢复前分类").unwrap();
    let before = t.snapshot().unwrap();
    let recovery = t
        .restore_backup(&prepared, &prepared.preview.token)
        .unwrap();
    assert_eq!(t.snapshot().unwrap(), original);
    let reference = original.dishes[0].image.as_ref().unwrap();
    assert!(t.read_image(reference).is_ok());
    let old = prepare(Path::new(&recovery)).unwrap();
    assert_eq!(old.data, before);
    drop(t);
    assert_eq!(
        MenuService::open(target.path())
            .unwrap()
            .snapshot()
            .unwrap(),
        original
    );
}
fn archive(path: &Path, manifest: &Manifest, extra: &[(&str, &[u8])]) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    zip.start_file("manifest.json", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(&serde_json::to_vec(manifest).unwrap())
        .unwrap();
    for (name, bytes) in extra {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap();
}

#[test]
fn legacy_format_two_backups_upgrade_without_losing_links_and_extended_backups_are_strict() {
    use serde_json::json;
    let out = tempfile::tempdir().unwrap();
    let file = out.path().join("legacy.shmenu");
    let mut raw = json!({"format":"SweetHomeMenu","version":2,"data":{
        "categories":[{"id":1,"name":"荤菜"},{"id":5,"name":"水果"},{"id":99,"name":"自定义"}],
        "ingredients":[{"id":1,"name":"苹果","unit":"盒","image":null,"note":null,"aliases":[]}],
        "dishes":[{"id":10,"name":"苹果","image":null,"cooking":1,"preparation":1,"minutes":null,"categoryId":5}],
        "dishIngredients":[{"dishId":10,"ingredientId":1,"quantity":"1.000001","note":"原备注","optional":true}]
    }});
    let write = |raw: &serde_json::Value| {
        let mut zip = ZipWriter::new(File::create(&file).unwrap());
        zip.start_file("manifest.json", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&serde_json::to_vec(raw).unwrap()).unwrap();
        zip.finish().unwrap();
    };
    write(&raw);
    let prepared = prepare(&file).unwrap();
    assert!(prepared.data.dishes[0].fruit);
    assert_eq!(
        prepared.data.dish_ingredients[0].quantity.as_deref(),
        Some("1.000001")
    );
    assert_eq!(prepared.data.ingredients[0].unit, "盒");
    assert!(prepared
        .data
        .categories
        .iter()
        .any(|c| c.group_id == 99 && c.name == "未细分"));
    assert!(prepared
        .data
        .categories
        .iter()
        .any(|c| c.group_id == 1 && c.name == "禽类"));
    raw["data"]["categories"][0]["id"] = json!(i64::MAX);
    write(&raw);
    assert!(prepare(&file).is_err());
    let mut extended = serde_json::to_value(Manifest {
        format: "SweetHomeMenu".into(),
        version: 2,
        data_version: 2,
        data: prepared.data,
    })
    .unwrap();
    write(&extended);
    assert!(prepare(&file).is_ok());
    extended["data"]["categories"][0]["groupId"] = json!(999999);
    write(&extended);
    assert!(prepare(&file).is_err());
    extended["data"]["categories"][0]["groupId"] = json!(1);
    extended["dataVersion"] = json!(3);
    write(&extended);
    assert!(prepare(&file).is_err());
    extended["dataVersion"] = json!(2);
    extended["data"]["dishes"][0]
        .as_object_mut()
        .unwrap()
        .remove("fruit");
    write(&extended);
    assert!(prepare(&file).is_err());
    extended.as_object_mut().unwrap().remove("dataVersion");
    write(&extended);
    assert!(prepare(&file).is_err());
}
#[test]
fn record_backup_fields_dates_and_references_are_checked_and_older_data_is_supported() {
    use serde_json::json;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("history.shmenu");
    let mut service = MenuService::open(dir.path().join("source")).unwrap();
    let mut raw = json!({"format":"SweetHomeMenu", "version":2, "dataVersion":2, "data":service.snapshot().unwrap()});
    let write = |raw: &serde_json::Value| {
        let mut zip = ZipWriter::new(File::create(&file).unwrap());
        zip.start_file("manifest.json", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&serde_json::to_vec(raw).unwrap()).unwrap();
        zip.finish().unwrap();
    };
    raw["data"]["mealRecords"] =
        json!([{"id":1,"date":"2026-11-30","dishId":null,"name":"历史菜名","position":0}]);
    write(&raw);
    let prepared = prepare(&file).unwrap();
    assert_eq!(prepared.preview().meal_records, 1);
    service
        .restore_backup(&prepared, &prepared.preview.token)
        .unwrap();
    let before = service.snapshot().unwrap();
    for (field, value) in [
        ("date", json!("2026-02-29")),
        ("dishId", json!(999)),
        ("name", json!("")),
        ("position", json!(-1)),
        ("id", json!(9_007_199_254_740_992_i64)),
    ] {
        let mut bad = raw.clone();
        bad["data"]["mealRecords"][0][field] = value;
        write(&bad);
        assert!(prepare(&file).is_err(), "{field}");
    }
    let mut missing = raw.clone();
    missing["data"]["mealRecords"][0]
        .as_object_mut()
        .unwrap()
        .remove("dishId");
    write(&missing);
    assert!(prepare(&file).is_err());
    missing["data"]
        .as_object_mut()
        .unwrap()
        .remove("mealRecords");
    write(&missing);
    assert!(prepare(&file).is_err());
    assert_eq!(service.snapshot().unwrap(), before);
    // Earlier format-2/dataVersion-1 archives had no records collection.
    missing["dataVersion"] = json!(1);
    write(&missing);
    let legacy = prepare(&file).unwrap();
    assert_eq!(legacy.preview().meal_records, 0);
    let recovery = service
        .restore_backup(&legacy, &legacy.preview.token)
        .unwrap();
    assert!(service.snapshot().unwrap().meal_records.is_empty());
    assert_eq!(prepare(Path::new(&recovery)).unwrap().data, before);
    raw["dataVersion"] = json!(1);
    write(&raw);
    assert!(
        prepare(&file).is_err(),
        "Records must not be silently accepted without the new data version"
    );
}

#[test]
fn invalid_backup_references_versions_paths_and_images_are_rejected_without_live_changes() {
    let dir = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let mut s = MenuService::open(dir.path()).unwrap();
    add_dish(&mut s);
    let before = s.snapshot().unwrap();
    let file = out.path().join("bad.shmenu");
    let mut m = Manifest {
        format: "SweetHomeMenu".into(),
        version: 2,
        data_version: 2,
        data: before.clone(),
    };
    archive(&file, &m, &[]);
    assert!(prepare(&file).is_err()); // Missing picture.
    m.data.dishes[0].image = None;
    archive(&file, &m, &[("../escape", b"x")]);
    assert!(prepare(&file).is_err());
    m.version = 1;
    archive(&file, &m, &[]);
    assert!(prepare(&file).is_err());
    m.version = 2;
    m.data.dish_ingredients[0].ingredient_id = 99999;
    archive(&file, &m, &[]);
    assert!(prepare(&file).is_err());
    m.data.dish_ingredients.clear();
    archive(&file, &m, &[]);
    assert!(prepare(&file).is_err());
    assert_eq!(s.snapshot().unwrap(), before);
}
#[test]
fn failure_to_save_recovery_aborts_restore_and_keeps_current_data() {
    let dir = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let mut s = MenuService::open(dir.path()).unwrap();
    let file = out.path().join("menu.shmenu");
    s.export_backup(&file).unwrap();
    let prepared = prepare(&file).unwrap();
    add_dish(&mut s);
    let before = s.snapshot().unwrap();
    fs::write(dir.path().join("recovery"), b"not a directory").unwrap();
    assert!(s
        .restore_backup(&prepared, &prepared.preview.token)
        .is_err());
    assert_eq!(s.snapshot().unwrap(), before);
}
#[test]
fn invalid_token_and_corrupted_archive_do_not_replace_data() {
    let dir = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let mut s = MenuService::open(dir.path()).unwrap();
    let file = out.path().join("menu.shmenu");
    s.export_backup(&file).unwrap();
    let prepared = prepare(&file).unwrap();
    assert!(s.restore_backup(&prepared, "wrong").is_err());
    fs::write(&file, b"broken zip").unwrap();
    assert!(prepare(&file).is_err());
    assert_eq!(s.snapshot().unwrap().ingredients.len(), 20);
}
