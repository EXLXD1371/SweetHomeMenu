use super::*;
use base64::Engine;
use std::{fs, path::PathBuf};
struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self(std::env::temp_dir().join(format!(
                "sweethome-service-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            )))
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn row(id: i64, amount: Option<&str>, note: Option<&str>, optional: bool) -> RowInput {
    RowInput {
        ingredient_id: id,
        quantity: amount.map(str::to_owned),
        note: note.map(str::to_owned),
        optional,
    }
}
fn dish(name: &str, rows: Vec<RowInput>) -> DishInput {
    DishInput {
        fruit: None,
        id: None,
        name: name.into(),
        image: None,
        cooking: 1,
        preparation: 2,
        minutes: Some(15),
        category_id: Some(1),
        rows,
        allow_duplicate: false,
    }
}
fn ingredient(name: &str, unit: &str) -> IngredientInput {
    IngredientInput {
        group_id: None,
        id: None,
        name: name.into(),
        unit: unit.into(),
        image: None,
        note: None,
        aliases: vec![],
    }
}
fn error_code(error: Error) -> &'static str {
    if let Error::Business(code, _) = error {
        code
    } else {
        panic!("unexpected error: {error}")
    }
}

#[test]
fn dish_crud_is_atomic_persistent_and_preserves_duplicate_choice() {
    let dir = Directory::new();
    let mut s = MenuService::open(&dir.0).unwrap();
    let mut input = dish(
        "  番茄蛋  ",
        vec![row(1, Some("1.500001"), Some("  中等  "), false)],
    );
    let id = s.save_dish(input.clone()).unwrap();
    let data = s.snapshot().unwrap();
    assert_eq!(data.dishes[0].name, "番茄蛋");
    assert_eq!(
        data.dish_ingredients[0].quantity.as_deref(),
        Some("1.500001")
    );
    assert_eq!(
        error_code(s.save_dish(input.clone()).unwrap_err()),
        "duplicate_dish"
    );
    input.allow_duplicate = true;
    let duplicate = s.save_dish(input.clone()).unwrap();
    assert_ne!(id, duplicate);
    input.id = Some(id);
    input.rows = vec![row(2, None, None, true)];
    input.minutes = None;
    s.save_dish(input.clone()).unwrap();
    let before = s.snapshot().unwrap();
    input.rows = vec![row(9999, None, None, false)];
    input.name = "不应保存".into();
    assert!(s.save_dish(input).is_err());
    assert_eq!(s.snapshot().unwrap(), before);
    drop(s);
    let mut s = MenuService::open(&dir.0).unwrap();
    assert_eq!(s.snapshot().unwrap(), before);
    s.delete_dish(id).unwrap();
    let data = s.snapshot().unwrap();
    assert!(!data.dish_ingredients.iter().any(|r| r.dish_id == id));
    assert_eq!(data.ingredients.len(), 20);
}

#[test]
fn service_rejects_invalid_fields_before_mutation() {
    let dir = Directory::new();
    let mut s = MenuService::open(&dir.0).unwrap();
    let original = s.snapshot().unwrap();
    for amount in ["0", "-1", "0.0000001", "1000000000000.000001", "1e2"] {
        assert!(s
            .save_dish(dish("x", vec![row(1, Some(amount), None, false)]))
            .is_err());
    }
    assert!(s
        .save_dish(dish(" ", vec![row(1, None, None, false)]))
        .is_err());
    assert!(s.save_dish(dish("x", vec![])).is_err());
    assert!(s
        .save_dish(dish(
            "x",
            vec![row(1, None, None, false), row(1, None, None, false)]
        ))
        .is_err());
    let mut d = dish("x", vec![row(1, None, None, false)]);
    d.category_id = Some(9999);
    assert!(s.save_dish(d).is_err());
    assert_eq!(s.snapshot().unwrap(), original);
}

#[test]
fn ingredient_names_aliases_and_reference_protection_are_actionable() {
    let dir = Directory::new();
    let mut s = MenuService::open(&dir.0).unwrap();
    let mut i = ingredient(" Pepper ", " 克 ");
    i.aliases = vec![" Paprika ".into(), "paprika".into()];
    let id = s.save_ingredient(i.clone()).unwrap();
    assert_eq!(
        error_code(s.save_ingredient(ingredient("PAPRIKA", "个")).unwrap_err()),
        "name_conflict"
    );
    i.id = Some(id);
    i.name = "Paprika".into();
    i.aliases = vec!["Pepper".into()];
    s.save_ingredient(i.clone()).unwrap();
    s.save_dish(dish("使用中", vec![row(id, None, None, false)]))
        .unwrap();
    i.unit = "个".into();
    assert_eq!(error_code(s.save_ingredient(i).unwrap_err()), "referenced");
    assert_eq!(
        error_code(s.delete_ingredient(id).unwrap_err()),
        "referenced"
    );
    let c = s.save_category(None, " 自定义 ").unwrap();
    let mut d = dish("分类菜", vec![row(2, None, None, false)]);
    d.category_id = Some(c);
    let did = s.save_dish(d).unwrap();
    s.save_category(Some(c), "新分类").unwrap();
    s.delete_category(c).unwrap();
    assert_eq!(
        s.snapshot()
            .unwrap()
            .dishes
            .iter()
            .find(|d| d.id == did)
            .unwrap()
            .category_id,
        None
    );
}

#[test]
fn summary_preserves_unknown_notes_and_optional_and_deduplicates_dishes() {
    let dir = Directory::new();
    let mut s = MenuService::open(&dir.0).unwrap();
    let a = s
        .save_dish(dish(
            "甲",
            vec![
                row(1, Some("0.1"), Some("切块"), false),
                row(2, Some("2"), None, true),
            ],
        ))
        .unwrap();
    let b = s
        .save_dish(dish(
            "乙",
            vec![
                row(1, Some("0.2"), None, false),
                row(2, None, Some("适量"), false),
            ],
        ))
        .unwrap();
    let c = s
        .save_dish(dish("丙", vec![row(1, None, None, false)]))
        .unwrap();
    let text = s.summarize(&[a, b, c, a]).unwrap().text;
    assert!(text.contains("番茄：0.3 个"));
    assert!(text.contains("切块（来自甲）"));
    assert!(text.contains("用量未指定（来自丙）"));
    assert!(text.contains("鸡蛋：适量（来自乙）"));
    assert!(text.contains("可选食材\n鸡蛋：2 个"));
    assert!(s.summarize(&[]).is_err());
    assert!(s.summarize(&[9999]).is_err());
}

#[test]
fn summary_can_exceed_i64_without_rounding() {
    let dir = Directory::new();
    let mut s = MenuService::open(&dir.0).unwrap();
    let mut ids = vec![];
    for n in 0..10 {
        ids.push(
            s.save_dish(dish(
                &format!("菜{n}"),
                vec![row(1, Some("1000000000000"), None, false)],
            ))
            .unwrap(),
        );
    }
    assert!(s
        .summarize(&ids)
        .unwrap()
        .text
        .contains("10000000000000 个"));
}

#[test]
fn merge_previews_quantities_notes_and_required_changes_then_migrates_aliases() {
    let dir = Directory::new();
    let mut s = MenuService::open(&dir.0).unwrap();
    let mut source = ingredient("自种番茄", "个");
    source.aliases = vec!["小红果".into()];
    let sid = s.save_ingredient(source).unwrap();
    let did = s
        .save_dish(dish(
            "沙拉",
            vec![
                row(sid, None, None, false),
                row(1, Some("0.3"), Some("切块"), true),
            ],
        ))
        .unwrap();
    let p = s.preview_merge(sid, 1).unwrap();
    assert_eq!(p.after[0].dish_id, did);
    assert!(!p.after[0].optional);
    assert!(p.after[0].note.as_deref().unwrap().contains("用量未指定"));
    s.merge_ingredients(p).unwrap();
    let data = s.snapshot().unwrap();
    assert_eq!(data.dish_ingredients.len(), 1);
    assert!(!data.ingredients.iter().any(|i| i.id == sid));
    let target = data.ingredients.iter().find(|i| i.id == 1).unwrap();
    assert!(target.aliases.contains(&"自种番茄".into()));
    assert!(target.aliases.contains(&"小红果".into()));
}

#[test]
fn stale_merge_different_units_and_overflow_do_not_mutate_data() {
    let dir = Directory::new();
    let mut s = MenuService::open(&dir.0).unwrap();
    assert_eq!(
        error_code(s.preview_merge(1, 3).unwrap_err()),
        "unit_mismatch"
    );
    let p = s.preview_merge(1, 2).unwrap();
    s.save_dish(dish("new", vec![row(1, None, None, false)]))
        .unwrap();
    let before = s.snapshot().unwrap();
    assert_eq!(
        error_code(s.merge_ingredients(p).unwrap_err()),
        "stale_preview"
    );
    assert_eq!(before, s.snapshot().unwrap());
    s.save_dish(dish(
        "overflow",
        vec![
            row(1, Some("1000000000000"), None, false),
            row(2, Some("0.000001"), None, false),
        ],
    ))
    .unwrap();
    let before = s.snapshot().unwrap();
    assert_eq!(
        error_code(s.preview_merge(1, 2).unwrap_err()),
        "quantity_overflow"
    );
    assert_eq!(before, s.snapshot().unwrap());
}

#[test]
fn images_persist_share_references_and_cleanup_only_unreferenced_files() {
    let dir = Directory::new();
    let mut s = MenuService::open(&dir.0).unwrap();
    let bytes = include_bytes!("../../../src-tauri/icons/icon.png");
    let data = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    );
    let mut d = dish("图片菜", vec![row(1, None, None, false)]);
    d.image = Some(data.clone());
    let id = s.save_dish(d).unwrap();
    let reference = s.snapshot().unwrap().dishes[0].image.clone().unwrap();
    let thumb = s.read_thumbnail(&reference).unwrap();
    assert!(thumb.starts_with("data:image/jpeg;base64,"));
    assert_eq!(thumb, s.read_thumbnail(&reference).unwrap());
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(thumb.split_once(',').unwrap().1)
        .unwrap();
    let small = image::load_from_memory(&decoded).unwrap();
    assert!(small.width() <= 640 && small.height() <= 426);
    assert!(s.read_thumbnail("images/../../secret").is_err());
    assert!(reference.starts_with("images/"));
    assert!(dir.0.join(&reference).is_file());
    let mut i = ingredient("图片食材", "克");
    i.image = Some(data);
    let iid = s.save_ingredient(i).unwrap();
    drop(s);
    let mut s = MenuService::open(&dir.0).unwrap();
    assert!(s
        .read_image(&reference)
        .unwrap()
        .starts_with("data:image/png;base64,"));
    s.delete_dish(id).unwrap();
    s.cleanup_images().unwrap();
    assert!(dir.0.join(&reference).is_file());
    s.delete_ingredient(iid).unwrap();
    s.cleanup_images().unwrap();
    assert!(!dir.0.join(&reference).exists());
    assert!(s.read_thumbnail(&reference).is_err());
    assert_eq!(
        fs::read_dir(dir.0.join("thumbnails-v1")).unwrap().count(),
        0
    );
    assert!(s.read_image("images/../../secret").is_err());
    let mut invalid = dish("bad", vec![row(1, None, None, false)]);
    invalid.image = Some("data:image/png;base64,YmFk".into());
    assert!(s.save_dish(invalid).is_err());
}

#[test]
fn fruit_uses_its_own_ingredient_and_example_is_installed_once() {
    let dir = Directory::new();
    let mut service = MenuService::open(&dir.0).unwrap();
    service.install_fruit_catalog().unwrap();
    let data = service.snapshot().unwrap();
    assert_eq!(data.dishes.len(), 32);
    assert!(!data.dishes.iter().any(|dish| dish.name == "梨"));
    for name in ["水晶梨", "皇冠梨", "秋月梨", "李子"] {
        assert_eq!(
            data.dishes.iter().filter(|dish| dish.name == name).count(),
            1
        );
    }
    for dish in &data.dishes {
        let art = images::FRUIT_ART
            .iter()
            .find(|art| art.name == dish.name)
            .unwrap();
        let reference = dish.image.as_deref().unwrap();
        assert_eq!(reference, art.reference);
        let thumbnail = images::CATALOG_ART
            .iter()
            .find(|entry| entry.reference == reference)
            .unwrap()
            .thumbnail;
        assert_eq!(
            service.read_thumbnail(reference).unwrap(),
            format!(
                "data:image/jpeg;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(thumbnail)
            )
        );
        assert_eq!(
            service.read_image(reference).unwrap(),
            format!(
                "data:image/jpeg;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(art.original)
            )
        );
        let jpeg = image::ImageReader::with_format(
            std::io::Cursor::new(thumbnail),
            image::ImageFormat::Jpeg,
        );
        assert_eq!(jpeg.into_dimensions().unwrap(), (640, 426));
        let links: Vec<_> = data
            .dish_ingredients
            .iter()
            .filter(|r| r.dish_id == dish.id)
            .collect();
        assert_eq!(links.len(), 1);
        assert!(data
            .ingredients
            .iter()
            .any(|i| i.id == links[0].ingredient_id && i.name == dish.name));
    }
    let apple = data.dishes.iter().find(|d| d.name == "苹果").unwrap();
    assert_eq!(apple.name, "苹果");
    assert!(service.read_image(apple.image.as_ref().unwrap()).is_ok());
    let category = data.categories.iter().find(|c| c.name == "水果").unwrap();
    assert_eq!(apple.category_id, Some(category.id));
    let mut input = dish("雪梨", vec![row(1, None, None, false)]);
    input.category_id = Some(category.id);
    let pear = service.save_dish(input.clone()).unwrap();
    let data = service.snapshot().unwrap();
    let links: Vec<_> = data
        .dish_ingredients
        .iter()
        .filter(|r| r.dish_id == pear)
        .collect();
    assert_eq!(links.len(), 1);
    let ingredient = data
        .ingredients
        .iter()
        .find(|i| i.id == links[0].ingredient_id)
        .unwrap();
    assert_eq!(ingredient.name, "雪梨");
    assert!(service
        .preview_merge(
            ingredient.id,
            data.dish_ingredients
                .iter()
                .find(|r| r.dish_id == apple.id)
                .unwrap()
                .ingredient_id
        )
        .is_err());
    input.id = Some(pear);
    input.name = "黄桃".into();
    input.rows.clear();
    service.save_dish(input).unwrap();
    let data = service.snapshot().unwrap();
    let peach = data.ingredients.iter().find(|i| i.name == "黄桃").unwrap();
    assert!(data
        .dish_ingredients
        .iter()
        .any(|r| r.dish_id == pear && r.ingredient_id == peach.id));
    service.delete_dish(apple.id).unwrap();
    service.install_fruit_catalog().unwrap();
    assert_eq!(service.snapshot().unwrap().dishes.len(), 32);
}
