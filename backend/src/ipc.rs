//! JSON requests shared by the desktop Tauri commands and iOS host.
use crate::{
    database::Error,
    management::{Entity, ManagementPreview, Operation},
    records::MealEntry,
    service::{DishInput, IngredientInput, MenuService, MergePreview},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Snapshot,
    MealRecords {
        start: String,
        end: String,
    },
    MealDates,
    SaveMealRecord {
        date: String,
        entries: Vec<MealEntry>,
    },
    SaveDish {
        input: DishInput,
    },
    DeleteDish {
        id: i64,
    },
    SaveIngredient {
        input: IngredientInput,
    },
    DeleteIngredient {
        id: i64,
    },
    SaveCategory {
        id: Option<i64>,
        name: String,
    },
    SaveSubcategory {
        id: Option<i64>,
        name: String,
        #[serde(rename = "groupId")]
        group_id: i64,
    },
    SaveGroup {
        entity: Entity,
        id: Option<i64>,
        name: String,
    },
    PreviewManagement {
        operation: Operation,
    },
    ExecuteManagement {
        preview: ManagementPreview,
    },
    DeleteCategory {
        id: i64,
    },
    PreviewMerge {
        source: i64,
        target: i64,
    },
    MergeIngredients {
        preview: Box<MergePreview>,
    },
    Summarize {
        ids: Vec<i64>,
    },
    ReadImage {
        reference: String,
    },
    ReadThumbnail {
        reference: String,
    },
}

#[derive(Debug, Serialize)]
pub struct CommandError {
    pub code: String,
    pub message: String,
}
impl From<Error> for CommandError {
    fn from(error: Error) -> Self {
        let code = match &error {
            Error::Business(code, _) => *code,
            Error::Io(_) => "storage",
            _ => "database",
        };
        Self {
            code: code.into(),
            message: error.to_string(),
        }
    }
}

fn dispatch(service: &mut MenuService, request: Request) -> Result<Value, Error> {
    Ok(match request {
        Request::Snapshot => json!(service.snapshot()?),
        Request::MealRecords { start, end } => json!(service.meal_records(&start, &end)?),
        Request::MealDates => json!(service.meal_dates()?),
        Request::SaveMealRecord { date, entries } => {
            json!(service.save_meal_record(&date, &entries)?)
        }
        Request::SaveDish { input } => json!(service.save_dish(input)?),
        Request::DeleteDish { id } => {
            service.delete_dish(id)?;
            Value::Null
        }
        Request::SaveIngredient { input } => json!(service.save_ingredient(input)?),
        Request::DeleteIngredient { id } => {
            service.delete_ingredient(id)?;
            Value::Null
        }
        Request::SaveCategory { id, name } => json!(service.save_category(id, &name)?),
        Request::SaveSubcategory { id, name, group_id } => {
            json!(service.save_subcategory(id, &name, group_id)?)
        }
        Request::SaveGroup { entity, id, name } => json!(service.save_group(entity, id, &name)?),
        Request::PreviewManagement { operation } => json!(service.preview_management(operation)?),
        Request::ExecuteManagement { preview } => {
            service.execute_management(preview)?;
            Value::Null
        }
        Request::DeleteCategory { id } => {
            service.delete_category(id)?;
            Value::Null
        }
        Request::PreviewMerge { source, target } => json!(service.preview_merge(source, target)?),
        Request::MergeIngredients { preview } => {
            service.merge_ingredients(*preview)?;
            Value::Null
        }
        Request::Summarize { ids } => json!(service.summarize(&ids)?),
        Request::ReadImage { reference } => json!(service.read_image(&reference)?),
        Request::ReadThumbnail { reference } => json!(service.read_thumbnail(&reference)?),
    })
}

pub fn execute(service: &mut MenuService, request: Request) -> Result<Value, CommandError> {
    let mutation = matches!(
        &request,
        Request::SaveDish { .. }
            | Request::DeleteDish { .. }
            | Request::SaveIngredient { .. }
            | Request::DeleteIngredient { .. }
            | Request::MergeIngredients { .. }
            | Request::ExecuteManagement { .. }
    );
    let result = dispatch(service, request).map_err(CommandError::from);
    if mutation && result.is_ok() {
        let _ = service.cleanup_images();
    }
    result
}
