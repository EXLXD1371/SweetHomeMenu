use super::*;
use crate::{
    backup,
    service::{DishInput, RowInput},
};
use std::io::{Cursor, Read};

fn dish(s: &mut MenuService, name: &str) -> i64 {
    s.save_dish(DishInput {
        id: None,
        name: name.into(),
        image: None,
        fruit: Some(false),
        cooking: 1,
        preparation: 1,
        minutes: None,
        category_id: None,
        allow_duplicate: false,
        rows: vec![RowInput {
            ingredient_id: 1,
            quantity: None,
            note: None,
            optional: false,
        }],
    })
    .unwrap()
}
fn select(id: i64) -> MealEntry {
    MealEntry {
        id: None,
        dish_id: Some(id),
    }
}
fn keep(row: &MealRecord) -> MealEntry {
    MealEntry {
        id: Some(row.id),
        dish_id: row.dish_id,
    }
}

#[test]
fn calendar_validation_and_inclusive_date_ranges() {
    for value in ["2024-02-29", "2000-02-29", "0001-01-01", "9999-12-31"] {
        assert!(valid_date(value));
    }
    for value in [
        "1900-02-29",
        "2026-02-29",
        "2026-04-31",
        "0000-01-01",
        "2026-00-10",
        "2026-12-00",
        "2026-1-01",
        "今天",
        "２０２６-01-01",
        "2026-01-01T00:00:00",
    ] {
        assert!(!valid_date(value), "{value}");
    }
    let dir = tempfile::tempdir().unwrap();
    let mut s = MenuService::open(dir.path()).unwrap();
    let id = dish(&mut s, "红烧肉");
    for date in ["2026-01-01", "2026-01-02", "2026-01-03"] {
        s.save_meal_record(date, &[select(id)]).unwrap();
    }
    assert_eq!(s.meal_records("2026-01-01", "2026-01-02").unwrap().len(), 2);
    assert_eq!(s.meal_records("2026-01-02", "2026-01-02").unwrap().len(), 1);
    assert_eq!(
        s.meal_dates().unwrap(),
        ["2026-01-03", "2026-01-02", "2026-01-01"]
    );
    assert!(s.meal_records("2026-01-03", "2026-01-02").is_err());
    assert!(s.save_meal_record("2026-02-29", &[select(id)]).is_err());
}

#[test]
fn saves_are_atomic_reopen_persists_and_names_survive_catalog_changes() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = MenuService::open(dir.path()).unwrap();
    let a = dish(&mut s, "红烧肉");
    let b = dish(&mut s, "青椒肉丝");
    let date = "2026-11-30";
    let original = s.save_meal_record(date, &[select(a), select(b)]).unwrap();
    for entries in [
        vec![select(a), select(a)],
        vec![select(99999)],
        vec![MealEntry {
            id: None,
            dish_id: None,
        }],
        vec![keep(&original[0]), keep(&original[0])],
    ] {
        assert!(s.save_meal_record(date, &entries).is_err());
        assert_eq!(s.meal_records(date, date).unwrap(), original);
    }
    assert!(s
        .save_meal_record("2026-11-29", &[keep(&original[0])])
        .is_err());
    s.db.write(|tx| {
        tx.execute("UPDATE dishes SET name='改名后的菜' WHERE id=?1", [a])?;
        Ok(())
    })
    .unwrap();
    s.delete_dish(b).unwrap();
    let history = s.meal_records(date, date).unwrap();
    assert_eq!(history[0].name, "红烧肉");
    assert_eq!(history[1].name, "青椒肉丝");
    assert_eq!(history[1].dish_id, None);
    let c = dish(&mut s, "新菜");
    let updated = s
        .save_meal_record(date, &[keep(&history[1]), keep(&history[0]), select(c)])
        .unwrap();
    assert_eq!(updated[0].id, history[1].id);
    drop(s);
    let mut s = MenuService::open(dir.path()).unwrap();
    assert_eq!(s.meal_records(date, date).unwrap(), updated);
    assert!(s.save_meal_record(date, &[]).unwrap().is_empty());
    assert!(s.meal_dates().unwrap().is_empty());
}

#[test]
fn four_exports_preserve_unicode_escape_content_and_do_not_overwrite_on_failure() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = MenuService::open(dir.path()).unwrap();
    let name = "肉,\"香\"\n<炖>|*菜*";
    let a = dish(&mut s, name);
    let b = dish(&mut s, "=1+1");
    let date = "2026-11-30";
    s.save_meal_record(date, &[select(a), select(b)]).unwrap();
    let txt = String::from_utf8(s.meal_export(date, date, ExportFormat::Txt).unwrap()).unwrap();
    assert!(txt.contains("2026-11-30\r\n- 肉,"));
    let md = String::from_utf8(s.meal_export(date, date, ExportFormat::Markdown).unwrap()).unwrap();
    assert!(md.contains("<br>&lt;炖&gt;\\|\\*菜\\*"));
    let csv = String::from_utf8(s.meal_export(date, date, ExportFormat::Csv).unwrap()).unwrap();
    assert!(csv.starts_with('\u{feff}'));
    assert!(csv.contains("\"肉,\"\"香\"\"\n<炖>|*菜*\""));
    assert!(csv.contains("\"'=1+1\""));
    let xlsx = s.meal_export(date, date, ExportFormat::Xlsx).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(&xlsx)).unwrap();
    let mut strings = String::new();
    archive
        .by_name("xl/sharedStrings.xml")
        .unwrap()
        .read_to_string(&mut strings)
        .unwrap();
    assert!(strings.contains("肉,"));
    assert!(strings.contains("&lt;炖&gt;|*菜*"));
    assert!(strings.contains("=1+1"));
    let mut sheet = String::new();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(
        !sheet.contains("<f>"),
        "Dish names must never become formulas"
    );
    assert!(sheet.contains("r=\"B3\" t=\"s\""));
    assert!(sheet.contains("autoFilter"));
    for format in [
        ExportFormat::Txt,
        ExportFormat::Markdown,
        ExportFormat::Csv,
        ExportFormat::Xlsx,
    ] {
        let bytes = s.meal_export(date, date, format).unwrap();
        let file = dir.path().join(format!("记录.{}", format.extension()));
        write_export(&file, &bytes, format).unwrap();
        assert_eq!(std::fs::read(file).unwrap(), bytes);
        assert!(s.meal_export("2026-11-29", "2026-11-29", format).is_err());
    }
    let file = dir.path().join("keep.txt");
    std::fs::write(&file, "原文件").unwrap();
    assert!(write_export(&file, &xlsx, ExportFormat::Xlsx).is_err());
    assert_eq!(std::fs::read_to_string(file).unwrap(), "原文件");
}

#[test]
fn complete_backup_restores_history_and_recovery_retains_previous_history() {
    let dir = tempfile::tempdir().unwrap();
    let target = tempfile::tempdir().unwrap();
    let mut source = MenuService::open(dir.path()).unwrap();
    let a = dish(&mut source, "保留的菜");
    let b = dish(&mut source, "删除的菜");
    source
        .save_meal_record("2026-11-30", &[select(a), select(b)])
        .unwrap();
    source.delete_dish(b).unwrap();
    let expected = source.snapshot().unwrap();
    let file = dir.path().join("with-records.shmenu");
    source.export_backup(&file).unwrap();
    let prepared = backup::prepare(&file).unwrap();
    assert_eq!(prepared.preview().meal_records, 2);
    let mut dest = MenuService::open(target.path()).unwrap();
    let c = dish(&mut dest, "恢复前的菜");
    dest.save_meal_record("2025-01-01", &[select(c)]).unwrap();
    let before = dest.snapshot().unwrap();
    let recovery = dest
        .restore_backup(&prepared, &prepared.preview().token)
        .unwrap();
    assert_eq!(dest.snapshot().unwrap(), expected);
    let old = backup::prepare(Path::new(&recovery)).unwrap();
    dest.restore_backup(&old, &old.preview().token).unwrap();
    assert_eq!(dest.snapshot().unwrap(), before);
}
