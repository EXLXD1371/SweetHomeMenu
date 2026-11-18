use super::*;
use crate::service::{DishInput, RowInput};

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
