use super::*;
use crate::service::{DishInput, IngredientInput, RowInput};
fn operation(entity: Entity, action: Action, ids: Vec<i64>, target_id: Option<i64>) -> Operation {
    Operation {
        entity,
        action,
        ids,
        target_id,
        merge_matching: false,
    }
}
fn add_dish(service: &mut MenuService, name: &str, category_id: i64, fruit: bool) -> i64 {
    service
        .save_dish(DishInput {
            id: None,
            name: name.into(),
            image: None,
            cooking: 1,
            preparation: 2,
            minutes: None,
            category_id: Some(category_id),
            fruit: Some(fruit),
            rows: vec![RowInput {
                ingredient_id: 1,
                quantity: Some("0.123456".into()),
                note: Some("保留备注".into()),
                optional: true,
            }],
            allow_duplicate: false,
        })
        .unwrap()
}
#[test]
fn hierarchy_moves_merges_and_deletes_preserve_dish_contents_and_are_atomic() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = MenuService::open(dir.path()).unwrap();
    let a = s.save_group(Entity::DishGroup, None, "甲组").unwrap();
    let b = s.save_group(Entity::DishGroup, None, "乙组").unwrap();
    let ac = s.save_subcategory(None, "同名子分类", a).unwrap();
    let bc = s.save_subcategory(None, "同名子分类", b).unwrap();
    assert!(s.save_subcategory(None, " 同名子分类 ", a).is_err());
    let d = add_dish(&mut s, "测试菜", ac, false);
    let before = s.snapshot().unwrap();
    let op = operation(Entity::DishGroup, Action::Merge, vec![a], Some(b));
    assert!(s.preview_management(op.clone()).is_err());
    assert_eq!(before, s.snapshot().unwrap());
    let preview = s
        .preview_management(Operation {
            merge_matching: true,
            ..op
        })
        .unwrap();
    assert_eq!(before, s.snapshot().unwrap());
    s.execute_management(preview).unwrap();
    let after = s.snapshot().unwrap();
    assert_eq!(before.dish_ingredients, after.dish_ingredients);
    assert_eq!(
        after.dishes.iter().find(|x| x.id == d).unwrap().category_id,
        Some(bc)
    );
    let preview = s
        .preview_management(operation(Entity::DishGroup, Action::Delete, vec![b], None))
        .unwrap();
    s.execute_management(preview).unwrap();
    let final_data = s.snapshot().unwrap();
    assert_eq!(final_data.dishes[0].category_id, None);
    assert_eq!(before.dish_ingredients, final_data.dish_ingredients);
    drop(s);
    assert_eq!(
        MenuService::open(dir.path()).unwrap().snapshot().unwrap(),
        final_data
    );
}
#[test]
fn ingredient_groups_and_batch_delete_protect_references_and_stale_previews() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = MenuService::open(dir.path()).unwrap();
    let unused = s
        .save_ingredient(IngredientInput {
            id: None,
            name: "无引用食材".into(),
            unit: "克".into(),
            aliases: vec![],
            image: None,
            note: None,
            group_id: Some(1),
        })
        .unwrap();
    add_dish(&mut s, "引用菜", 1, false);
    let before = s.snapshot().unwrap();
    let blocked = s
        .preview_management(operation(
            Entity::Ingredient,
            Action::Delete,
            vec![unused, 1],
            None,
        ))
        .unwrap_err()
        .to_string();
    assert!(blocked.contains("被引用（1）"));
    assert!(blocked.contains("可删除（1）：无引用食材"));
    assert_eq!(before, s.snapshot().unwrap());
    let preview = s
        .preview_management(operation(
            Entity::Ingredient,
            Action::Move,
            vec![1, unused],
            Some(2),
        ))
        .unwrap();
    s.save_group(Entity::IngredientGroup, Some(2), "新组名")
        .unwrap();
    assert!(s.execute_management(preview).is_err());
    let preview = s
        .preview_management(operation(
            Entity::Ingredient,
            Action::Move,
            vec![1, unused],
            Some(2),
        ))
        .unwrap();
    s.execute_management(preview).unwrap();
    let preview = s
        .preview_management(operation(
            Entity::IngredientGroup,
            Action::Delete,
            vec![2],
            None,
        ))
        .unwrap();
    s.execute_management(preview).unwrap();
    let after = s.snapshot().unwrap();
    assert_eq!(before.dish_ingredients, after.dish_ingredients);
    assert!(after
        .ingredients
        .iter()
        .filter(|i| [1, unused].contains(&i.id))
        .all(|i| i.group_id.is_none()));
}
#[test]
fn fruit_behavior_survives_renaming_moving_and_deleting_categories() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = MenuService::open(dir.path()).unwrap();
    let fruit = s
        .snapshot()
        .unwrap()
        .categories
        .iter()
        .find(|c| c.name == "水果")
        .unwrap()
        .id;
    let id = add_dish(&mut s, "测试水果", fruit, true);
    let before = s.snapshot().unwrap();
    let preview = s
        .preview_management(operation(Entity::Dish, Action::Move, vec![id], Some(1)))
        .unwrap();
    assert!(preview.lines[0].contains("荤菜／未细分"));
    s.execute_management(preview).unwrap();
    s.save_group(Entity::DishGroup, Some(5), "鲜果").unwrap();
    let preview = s
        .preview_management(operation(Entity::Category, Action::Delete, vec![1], None))
        .unwrap();
    s.execute_management(preview).unwrap();
    let after = s.snapshot().unwrap();
    assert!(after.dishes[0].fruit);
    assert_eq!(after.dishes[0].category_id, None);
    assert_eq!(before.dish_ingredients, after.dish_ingredients);
    let item = after
        .ingredients
        .iter()
        .find(|i| i.name == "测试水果")
        .unwrap();
    assert!(s
        .save_ingredient(IngredientInput {
            id: Some(item.id),
            name: "错误改名".into(),
            unit: item.unit.clone(),
            image: None,
            note: None,
            aliases: vec![],
            group_id: None
        })
        .is_err());
}
#[test]
fn ordering_requires_the_full_sibling_set_and_persists() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = MenuService::open(dir.path()).unwrap();
    let before = s.snapshot().unwrap();
    let mut ids: Vec<_> = before.dish_groups.iter().map(|g| g.id).collect();
    ids.reverse();
    assert!(s
        .preview_management(operation(Entity::DishGroup, Action::Reorder, vec![1], None))
        .is_err());
    let preview = s
        .preview_management(operation(
            Entity::DishGroup,
            Action::Reorder,
            ids.clone(),
            None,
        ))
        .unwrap();
    s.execute_management(preview).unwrap();
    drop(s);
    assert_eq!(
        MenuService::open(dir.path())
            .unwrap()
            .snapshot()
            .unwrap()
            .dish_groups
            .iter()
            .map(|g| g.id)
            .collect::<Vec<_>>(),
        ids
    );
}
