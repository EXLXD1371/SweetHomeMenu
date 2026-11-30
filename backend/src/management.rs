//! Transactional group management with previews bound to the database snapshot.
use crate::{
    database::{validate_dishes, Result},
    service::{business, label, must_exist, snapshot, Group, MenuService},
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Entity {
    DishGroup,
    Category,
    IngredientGroup,
    Dish,
    Ingredient,
}
impl Entity {
    fn table(self) -> &'static str {
        match self {
            Self::DishGroup => "dish_groups",
            Self::Category => "categories",
            Self::IngredientGroup => "ingredient_groups",
            Self::Dish => "dishes",
            Self::Ingredient => "ingredients",
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Move,
    Delete,
    Merge,
    Reorder,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Operation {
    pub entity: Entity,
    pub action: Action,
    pub ids: Vec<i64>,
    pub target_id: Option<i64>,
    #[serde(default)]
    pub merge_matching: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManagementPreview {
    pub operation: Operation,
    pub token: String,
    pub lines: Vec<String>,
}
pub(crate) fn groups(c: &Connection, table: &str) -> Result<Vec<Group>> {
    let fruit = if table == "dish_groups" {
        "fruit_default"
    } else {
        "0"
    };
    Ok(c.prepare(&format!(
        "SELECT id,name,position,{fruit} FROM {table} ORDER BY position,id"
    ))?
    .query_map([], |r| {
        Ok(Group {
            id: r.get(0)?,
            name: r.get(1)?,
            position: r.get(2)?,
            fruit_default: r.get(3)?,
        })
    })?
    .collect::<rusqlite::Result<_>>()?)
}
fn fingerprint(c: &Connection, operation: &Operation) -> Result<String> {
    let bytes = serde_json::to_vec(&(snapshot(c)?, operation))
        .map_err(|_| business("validation", "无法创建操作预览"))?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}
fn record_name(c: &Connection, entity: Entity, id: i64) -> Result<String> {
    if entity == Entity::Category {
        return Ok(c.query_row(
            "SELECT g.name || '／' || c.name FROM categories c JOIN dish_groups g ON g.id=c.group_id WHERE c.id=?1",
            [id],
            |r| r.get(0),
        )?);
    }
    Ok(c.query_row(
        &format!("SELECT name FROM {} WHERE id=?1", entity.table()),
        [id],
        |r| r.get(0),
    )?)
}
fn apply(c: &Connection, op: &Operation) -> Result<Vec<String>> {
    use Action::*;
    use Entity::*;
    let unique: BTreeSet<_> = op.ids.iter().copied().collect();
    if unique.is_empty() || unique.len() != op.ids.len() {
        return Err(business("validation", "请选择不重复的管理条目"));
    }
    for &id in &op.ids {
        must_exist(c, op.entity.table(), id)?;
    }
    let mut lines = Vec::new();
    if op.entity == Ingredient && op.action == Delete {
        let mut blocked = Vec::new();
        let mut deletable = Vec::new();
        for &id in &op.ids {
            let name = record_name(c, Ingredient, id)?;
            let count: i64 = c.query_row(
                "SELECT COUNT(*) FROM dish_ingredients WHERE ingredient_id=?1",
                [id],
                |r| r.get(0),
            )?;
            if count > 0 {
                blocked.push(format!("{name}（{count} 道菜引用）"));
            } else {
                deletable.push(name);
            }
        }
        if !blocked.is_empty() {
            return Err(business("referenced", format!(
                "整批未删除。请取消被引用项，或先从食材编辑查看引用并替换、合并。\n被引用（{}）：{}\n可删除（{}）：{}",
                blocked.len(), blocked.join("、"), deletable.len(),
                if deletable.is_empty() { "无".into() } else { deletable.join("、") }
            )));
        }
    }
    if op.action == Reorder {
        if !matches!(op.entity, DishGroup | Category | IngredientGroup) {
            return Err(business("validation", "此类条目不支持排序"));
        }
        let peers: Vec<i64> = if op.entity == Category {
            let parent: i64 = c.query_row(
                "SELECT group_id FROM categories WHERE id=?1",
                [op.ids[0]],
                |r| r.get(0),
            )?;
            c.prepare("SELECT id FROM categories WHERE group_id=?1")?
                .query_map([parent], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        } else {
            c.prepare(&format!("SELECT id FROM {}", op.entity.table()))?
                .query_map([], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        };
        if unique != peers.into_iter().collect() {
            return Err(business("validation", "排序必须包含同一层的全部条目"));
        }
        for (position, id) in op.ids.iter().enumerate() {
            c.execute(
                &format!("UPDATE {} SET position=?1 WHERE id=?2", op.entity.table()),
                params![position as i64, id],
            )?;
        }
        return Ok(vec!["更新排列顺序".into()]);
    }
    if op.action == Merge
        && (!matches!(op.entity, DishGroup | Category | IngredientGroup)
            || op.ids.len() != 1
            || op.target_id.is_none())
    {
        return Err(business("validation", "合并需选择一个来源和目标分组"));
    }
    if op.action == Move && !matches!(op.entity, Category | Dish | Ingredient) {
        return Err(business("validation", "请选择分组内的成员移动"));
    }
    let target_entity = match (op.entity, op.action) {
        (Dish, Move) => Category,
        (Ingredient, Move) => IngredientGroup,
        (Category, Move) => DishGroup,
        _ => op.entity,
    };
    if let Some(target) = op.target_id {
        must_exist(c, target_entity.table(), target)?;
        if op.entity == target_entity && unique.contains(&target) {
            return Err(business("validation", "目标不能是来源条目"));
        }
        if matches!(op.entity, Dish | Ingredient) && op.action == Delete {
            return Err(business("validation", "删除条目不接受转移目标"));
        }
        lines.push(format!("目标：{}", record_name(c, target_entity, target)?));
    } else if op.action == Move && matches!(op.entity, Category | Dish) {
        return Err(business("validation", "请选择有效的目标分类"));
    }
    for &id in &op.ids {
        let name = record_name(c, op.entity, id)?;
        match (op.entity, op.action) {
            (Dish, Move) => {
                c.execute(
                    "UPDATE dishes SET category_id=?1 WHERE id=?2",
                    params![op.target_id, id],
                )?;
                lines.push(format!("移动菜品：{name}（食材和用量保留）"));
            }
            (Ingredient, Move) => {
                c.execute(
                    "UPDATE ingredients SET group_id=?1 WHERE id=?2",
                    params![op.target_id, id],
                )?;
                lines.push(format!("移动食材：{name}（单位和引用保留）"));
            }
            (Category, Move) => {
                let duplicate: bool = c.query_row("SELECT EXISTS(SELECT 1 FROM categories WHERE group_id=?1 AND name=?2 AND id<>?3)",params![op.target_id,name,id],|r|r.get(0))?;
                if duplicate {
                    return Err(business(
                        "name_conflict",
                        format!("目标大组已有子分类「{name}」，请先改名或合并子分类"),
                    ));
                }
                c.execute("UPDATE categories SET group_id=?1,position=(SELECT COALESCE(MAX(position),0)+1 FROM categories WHERE group_id=?1) WHERE id=?2",params![op.target_id,id])?;
                lines.push(format!("移动子分类及全部菜品：{name}"));
            }
            (Dish, Delete) => {
                c.execute("DELETE FROM dishes WHERE id=?1", [id])?;
                lines.push(format!("删除菜品：{name}（食材库条目保留）"));
            }
            (Ingredient, Delete) => {
                let count: i64 = c.query_row(
                    "SELECT COUNT(*) FROM dish_ingredients WHERE ingredient_id=?1",
                    [id],
                    |r| r.get(0),
                )?;
                if count > 0 {
                    return Err(business("referenced",format!("「{name}」被 {count} 道菜引用，整批未删除。请取消该项或先替换、合并食材")));
                }
                c.execute("DELETE FROM ingredients WHERE id=?1", [id])?;
                lines.push(format!("删除未引用食材：{name}"));
            }
            (Category, Delete | Merge) => {
                let names: Vec<String> = c
                    .prepare("SELECT name FROM dishes WHERE category_id=?1 ORDER BY id")?
                    .query_map([id], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?;
                c.execute(
                    "UPDATE dishes SET category_id=?1 WHERE category_id=?2",
                    params![op.target_id, id],
                )?;
                c.execute("DELETE FROM categories WHERE id=?1", [id])?;
                lines.push(format!(
                    "移除子分类「{name}」，保留 {} 道菜{}",
                    names.len(),
                    if op.target_id.is_none() {
                        "至未分类"
                    } else {
                        "并转移"
                    }
                ));
                lines.extend(names.into_iter().map(|n| format!("  菜品：{n}")));
            }
            (IngredientGroup, Delete | Merge) => {
                let count: i64 = c.query_row(
                    "SELECT COUNT(*) FROM ingredients WHERE group_id=?1",
                    [id],
                    |r| r.get(0),
                )?;
                c.execute(
                    "UPDATE ingredients SET group_id=?1 WHERE group_id=?2",
                    params![op.target_id, id],
                )?;
                c.execute("DELETE FROM ingredient_groups WHERE id=?1", [id])?;
                lines.push(format!(
                    "移除食材组「{name}」，保留 {count} 种食材{}",
                    if op.target_id.is_none() {
                        "至未分组"
                    } else {
                        "并转移"
                    }
                ));
            }
            (DishGroup, Delete | Merge) => {
                let children: Vec<(i64, String)> = c
                    .prepare(
                        "SELECT id,name FROM categories WHERE group_id=?1 ORDER BY position,id",
                    )?
                    .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<rusqlite::Result<_>>()?;
                lines.push(format!(
                    "移除大组「{name}」，包含 {} 个子分类，菜品全部保留",
                    children.len()
                ));
                for (child, child_name) in children {
                    if let Some(target) = op.target_id {
                        let matching: Option<i64> = c
                            .query_row(
                                "SELECT id FROM categories WHERE group_id=?1 AND name=?2",
                                params![target, child_name],
                                |r| r.get(0),
                            )
                            .optional()?;
                        if let Some(matching) = matching {
                            if !op.merge_matching {
                                return Err(business("name_conflict",format!("目标大组已有「{child_name}」，请先改名，或选择合并同名子分类后重新预览")));
                            }
                            lines.extend(apply(
                                c,
                                &Operation {
                                    entity: Category,
                                    action: Merge,
                                    ids: vec![child],
                                    target_id: Some(matching),
                                    merge_matching: false,
                                },
                            )?);
                        } else {
                            lines.extend(apply(
                                c,
                                &Operation {
                                    entity: Category,
                                    action: Move,
                                    ids: vec![child],
                                    target_id: Some(target),
                                    merge_matching: false,
                                },
                            )?);
                        }
                    } else {
                        lines.extend(apply(
                            c,
                            &Operation {
                                entity: Category,
                                action: Delete,
                                ids: vec![child],
                                target_id: None,
                                merge_matching: false,
                            },
                        )?);
                    }
                }
                c.execute("DELETE FROM dish_groups WHERE id=?1", [id])?;
            }
            _ => return Err(business("validation", "不支持此管理操作")),
        }
    }
    Ok(lines)
}
impl MenuService {
    pub fn save_group(&mut self, entity: Entity, id: Option<i64>, name: &str) -> Result<i64> {
        if !matches!(entity, Entity::DishGroup | Entity::IngredientGroup) {
            return Err(business("validation", "请选择大组或食材组"));
        }
        let name = label(name, "组名")?;
        if ["全部", "未分类", "未分组"].contains(&name.as_str()) {
            return Err(business("validation", "此名称为系统视图保留"));
        }
        self.db.write(|tx| {
            let table=entity.table();
            let conflict:bool=tx.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE name=?1 AND (?2 IS NULL OR id<>?2))"),params![name,id],|r|r.get(0))?;
            if conflict {return Err(business("name_conflict","该组名已存在"));}
            if let Some(id)=id {must_exist(tx,table,id)?; tx.execute(&format!("UPDATE {table} SET name=?1 WHERE id=?2"),params![name,id])?;Ok(id)}
            else {tx.execute(&format!("INSERT INTO {table}(name,position) VALUES (?1,(SELECT COALESCE(MAX(position),-1)+1 FROM {table}))"),[name])?;Ok(tx.last_insert_rowid())}
        })
    }
    pub fn save_subcategory(&mut self, id: Option<i64>, name: &str, group_id: i64) -> Result<i64> {
        let name = label(name, "子分类名称")?;
        self.db.write(|tx|{
            must_exist(tx,"dish_groups",group_id)?;
            let conflict:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM categories WHERE group_id=?1 AND name=?2 AND (?3 IS NULL OR id<>?3))",params![group_id,name,id],|r|r.get(0))?;
            if conflict {return Err(business("name_conflict","该大组下已有同名子分类"));}
            if let Some(id)=id {must_exist(tx,"categories",id)?;tx.execute("UPDATE categories SET name=?1,group_id=?2 WHERE id=?3",params![name,group_id,id])?;Ok(id)}
            else {tx.execute("INSERT INTO categories(name,group_id,position) VALUES (?1,?2,(SELECT COALESCE(MAX(position),-1)+1 FROM categories WHERE group_id=?2))",params![name,group_id])?;Ok(tx.last_insert_rowid())}
        })
    }
    pub fn preview_management(&mut self, operation: Operation) -> Result<ManagementPreview> {
        self.db.write(|tx| {
            let token = fingerprint(tx, &operation)?;
            tx.execute_batch("SAVEPOINT management_preview")?;
            let lines = apply(tx, &operation)?;
            validate_dishes(tx)?;
            tx.execute_batch("ROLLBACK TO management_preview; RELEASE management_preview")?;
            Ok(ManagementPreview {
                operation,
                token,
                lines,
            })
        })
    }
    pub fn execute_management(&mut self, preview: ManagementPreview) -> Result<()> {
        self.db.write(|tx| {
            if fingerprint(tx, &preview.operation)? != preview.token {
                return Err(business("stale_preview", "菜单已变化，请重新预览操作"));
            }
            let lines = apply(tx, &preview.operation)?;
            if lines != preview.lines {
                return Err(business("stale_preview", "预览内容不一致，请重新预览"));
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests;
