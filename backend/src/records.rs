//! Daily meal history. Names are captured at selection time and survive catalog edits.
use crate::{
    database::{Error, Result},
    service::{business, MenuService},
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, io::Write, path::Path};
use tempfile::NamedTempFile;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MealRecord {
    pub id: i64,
    pub date: String,
    pub dish_id: Option<i64>,
    pub name: String,
    pub position: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MealEntry {
    pub id: Option<i64>,
    pub dish_id: Option<i64>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Txt,
    Markdown,
    Csv,
    Xlsx,
}
impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Txt => "txt",
            Self::Markdown => "md",
            Self::Csv => "csv",
            Self::Xlsx => "xlsx",
        }
    }
}

// Fixed-width local calendar dates: no timezone conversion or permissive normalization.
pub(crate) fn valid_date(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || b.iter()
            .enumerate()
            .any(|(i, c)| i != 4 && i != 7 && !c.is_ascii_digit())
    {
        return false;
    }
    let year: u32 = value[..4].parse().unwrap();
    let month: u32 = value[5..7].parse().unwrap();
    let day: u32 = value[8..].parse().unwrap();
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        _ => 0,
    };
    year > 0 && day > 0 && day <= days
}
pub fn validate_range(start: &str, end: &str) -> Result<()> {
    if !valid_date(start) || !valid_date(end) {
        return Err(business("validation", "请选择有效日期（YYYY-MM-DD）"));
    }
    if start > end {
        return Err(business("validation", "开始日期不能晚于结束日期"));
    }
    Ok(())
}

pub(crate) fn records(c: &Connection, start: &str, end: &str) -> Result<Vec<MealRecord>> {
    Ok(c.prepare("SELECT id,date,dish_id,name,position FROM meal_records WHERE date>=?1 AND date<=?2 ORDER BY date,position,id")?
        .query_map(params![start, end], |r| Ok(MealRecord {
            id: r.get(0)?, date: r.get(1)?, dish_id: r.get(2)?, name: r.get(3)?, position: r.get(4)?,
        }))?.collect::<rusqlite::Result<_>>()?)
}

impl MenuService {
    pub fn meal_records(&self, start: &str, end: &str) -> Result<Vec<MealRecord>> {
        validate_range(start, end)?;
        records(&self.db.connection, start, end)
    }

    pub fn meal_dates(&self) -> Result<Vec<String>> {
        Ok(self
            .db
            .connection
            .prepare("SELECT DISTINCT date FROM meal_records ORDER BY date DESC")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Replace a day atomically. Existing entries keep their original names, including deleted dishes.
    /// New entries can only come from the current catalog; the client cannot supply arbitrary names.
    pub fn save_meal_record(
        &mut self,
        date: &str,
        entries: &[MealEntry],
    ) -> Result<Vec<MealRecord>> {
        validate_range(date, date)?;
        self.db.write(|tx| {
            let previous = records(tx, date, date)?;
            let mut record_ids = BTreeSet::new();
            let mut dish_ids = BTreeSet::new();
            let mut selected = Vec::new();
            for entry in entries {
                let (id, dish_id, name) = if let Some(id) = entry.id {
                    let old = previous.iter().find(|r| r.id == id && r.dish_id == entry.dish_id)
                        .ok_or_else(|| business("stale_record", "记录已变化，请重新加载当天记录"))?;
                    if !record_ids.insert(id) {
                        return Err(business("validation", "同一条记录不能重复添加"));
                    }
                    (Some(id), old.dish_id, old.name.clone())
                } else {
                    let dish_id = entry.dish_id.ok_or_else(|| business("validation", "请选择菜品库已有菜品"))?;
                    let name: String = tx.query_row("SELECT name FROM dishes WHERE id=?1", [dish_id], |r| r.get(0))
                        .optional()?.ok_or_else(|| business("not_found", "菜品已不存在，请刷新菜品库后重新选择"))?;
                    (None, Some(dish_id), name)
                };
                if dish_id.is_some_and(|id| !dish_ids.insert(id)) {
                    return Err(business("validation", "同一天不能重复添加同一道菜"));
                }
                selected.push((id, dish_id, name));
            }
            tx.execute("DELETE FROM meal_records WHERE date=?1", [date])?;
            for (position, (id, dish_id, name)) in selected.into_iter().enumerate() {
                tx.execute("INSERT INTO meal_records(id,date,dish_id,name,position) VALUES (?1,?2,?3,?4,?5)",
                    params![id, date, dish_id, name, position as i64])?;
            }
            records(tx, date, date)
        })
    }

    pub fn meal_export(&self, start: &str, end: &str, format: ExportFormat) -> Result<Vec<u8>> {
        let rows = self.meal_records(start, end)?;
        if rows.is_empty() {
            return Err(business("empty_records", "所选日期范围内没有已保存的记录"));
        }
        render_export(&rows, start, end, format)
    }
}

/// A cancelled/failed export must not truncate an existing file.
pub fn write_export(path: &Path, bytes: &[u8], format: ExportFormat) -> Result<()> {
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(format.extension()))
    {
        return Err(business(
            "validation",
            format!("文件扩展名必须为 .{}", format.extension()),
        ));
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = NamedTempFile::new_in(parent)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|e| Error::Io(e.error))?;
    Ok(())
}

fn csv_cell(value: &str) -> String {
    // Excel must treat user-controlled names as text even when they start with a formula marker.
    let prefix = if value.trim_start().starts_with(['=', '+', '-', '@'])
        || value.starts_with(['\t', '\r', '\n'])
    {
        "'"
    } else {
        ""
    };
    format!("\"{prefix}{}\"", value.replace('"', "\"\""))
}
fn markdown_cell(value: &str) -> String {
    let mut text = String::new();
    for ch in value.replace("\r\n", "\n").replace('\r', "\n").chars() {
        match ch {
            '\n' => text.push_str("<br>"),
            '&' => text.push_str("&amp;"),
            '<' => text.push_str("&lt;"),
            '>' => text.push_str("&gt;"),
            ch if ch.is_ascii_punctuation() => {
                text.push('\\');
                text.push(ch);
            }
            _ => text.push(ch),
        }
    }
    text
}
fn render_export(
    rows: &[MealRecord],
    start: &str,
    end: &str,
    format: ExportFormat,
) -> Result<Vec<u8>> {
    match format {
        ExportFormat::Txt => {
            let mut text = format!("用餐记录\r\n日期范围：{start} 至 {end}\r\n");
            let mut last = "";
            for row in rows {
                if last != row.date {
                    text.push_str(&format!("\r\n{}\r\n", row.date));
                    last = &row.date;
                }
                text.push_str(&format!("- {}\r\n", row.name.replace('\n', "\n  ")));
            }
            Ok(text.into_bytes())
        }
        ExportFormat::Markdown => {
            let mut text = format!(
                "# 用餐记录\n\n日期范围：{start} 至 {end}\n\n| 日期 | 菜名 |\n| --- | --- |\n"
            );
            for row in rows {
                text.push_str(&format!(
                    "| {} | {} |\n",
                    row.date,
                    markdown_cell(&row.name)
                ));
            }
            Ok(text.into_bytes())
        }
        ExportFormat::Csv => {
            let mut text = "\u{feff}日期,菜名\r\n".to_owned();
            for row in rows {
                text.push_str(&format!(
                    "{},{}\r\n",
                    csv_cell(&row.date),
                    csv_cell(&row.name)
                ));
            }
            Ok(text.into_bytes())
        }
        ExportFormat::Xlsx => {
            let xlsx_error = |e: rust_xlsxwriter::XlsxError| {
                business("export", format!("无法生成 Excel 文件：{e}"))
            };
            let mut workbook = rust_xlsxwriter::Workbook::new();
            let sheet = workbook.add_worksheet();
            sheet.set_name("用餐记录").map_err(xlsx_error)?;
            sheet.set_column_width(0, 16).map_err(xlsx_error)?;
            sheet.set_column_width(1, 48).map_err(xlsx_error)?;
            let header = rust_xlsxwriter::Format::new().set_bold();
            sheet
                .write_string_with_format(0, 0, "日期", &header)
                .map_err(xlsx_error)?;
            sheet
                .write_string_with_format(0, 1, "菜名", &header)
                .map_err(xlsx_error)?;
            sheet.set_freeze_panes(1, 0).map_err(xlsx_error)?;
            for (index, row) in rows.iter().enumerate() {
                let n = u32::try_from(index + 1)
                    .map_err(|_| business("export", "记录过多，请缩小日期范围"))?;
                sheet.write_string(n, 0, &row.date).map_err(xlsx_error)?;
                sheet.write_string(n, 1, &row.name).map_err(xlsx_error)?;
            }
            sheet
                .autofilter(0, 0, rows.len() as u32, 1)
                .map_err(xlsx_error)?;
            workbook.save_to_buffer().map_err(xlsx_error)
        }
    }
}

#[cfg(test)]
mod tests;
