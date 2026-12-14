use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use sweethome_core::backup::{self, BackupPreview, PreparedBackup};
use sweethome_core::management::{Entity, ManagementPreview, Operation};
use sweethome_core::records::{self, ExportFormat, MealEntry};
use sweethome_core::{
    database::Error,
    service::{DishInput, IngredientInput, MenuService, MergePreview},
};
use tauri::Manager;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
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
struct CommandError {
    code: String,
    message: String,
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

struct AppState {
    service: Arc<Mutex<MenuService>>,
    pending: Arc<Mutex<Option<PreparedBackup>>>,
    builtin_source: Option<std::path::PathBuf>,
}
fn unavailable() -> CommandError {
    CommandError {
        code: "unavailable".into(),
        message: "数据服务不可用，请重试或重启应用".into(),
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

#[tauri::command]
async fn menu_request(
    state: tauri::State<'_, AppState>,
    request: Request,
) -> Result<Value, CommandError> {
    let service = state.service.clone();
    let builtin_source = state.builtin_source.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut service = service.lock().map_err(|_| unavailable())?;
        if let Some(source) = builtin_source {
            service
                .install_builtin_catalog(&source)
                .map_err(CommandError::from)?;
        }
        let mutation = matches!(
            &request,
            Request::SaveDish { .. }
                | Request::DeleteDish { .. }
                | Request::SaveIngredient { .. }
                | Request::DeleteIngredient { .. }
                | Request::MergeIngredients { .. }
                | Request::ExecuteManagement { .. }
        );
        let result = dispatch(&mut service, request).map_err(CommandError::from);
        if mutation && result.is_ok() {
            let _ = service.cleanup_images();
        }
        result
    })
    .await
    .map_err(|_| unavailable())?
}

#[tauri::command]
async fn export_meal_records(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    start: String,
    end: String,
    format: ExportFormat,
) -> Result<Option<String>, CommandError> {
    let service = state.service.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Capture saved data before opening the dialog; release the service lock during selection.
        let bytes = service
            .lock()
            .map_err(|_| unavailable())?
            .meal_export(&start, &end, format)
            .map_err(CommandError::from)?;
        let Some(path) = app
            .dialog()
            .file()
            .add_filter("用餐记录", &[format.extension()])
            .set_file_name(format!("用餐记录_{start}_{end}.{}", format.extension()))
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = path.into_path().map_err(|_| unavailable())?;
        records::write_export(&path, &bytes, format).map_err(CommandError::from)?;
        Ok(Some(path.to_string_lossy().into_owned()))
    })
    .await
    .map_err(|_| unavailable())?
}

#[tauri::command]
async fn export_backup(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<Option<String>, CommandError> {
    let service = state.service.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = app
            .dialog()
            .file()
            .add_filter("家庭菜单备份", &["shmenu"])
            .set_file_name("家的菜单.shmenu")
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = path.into_path().map_err(|_| unavailable())?;
        service
            .lock()
            .map_err(|_| unavailable())?
            .export_backup(&path)
            .map_err(CommandError::from)?;
        Ok(Some(path.to_string_lossy().into_owned()))
    })
    .await
    .map_err(|_| unavailable())?
}

#[tauri::command]
async fn inspect_backup(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<Option<BackupPreview>, CommandError> {
    let pending = state.pending.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Clear any previous selection so a failed/cancelled preview cannot restore an old file.
        *pending.lock().map_err(|_| unavailable())? = None;
        let Some(path) = app
            .dialog()
            .file()
            .add_filter("家庭菜单备份", &["shmenu"])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let prepared = backup::prepare(&path.into_path().map_err(|_| unavailable())?)
            .map_err(CommandError::from)?;
        let preview = prepared.preview().clone();
        *pending.lock().map_err(|_| unavailable())? = Some(prepared);
        Ok(Some(preview))
    })
    .await
    .map_err(|_| unavailable())?
}

#[tauri::command]
async fn restore_backup(
    state: tauri::State<'_, AppState>,
    token: String,
) -> Result<String, CommandError> {
    let service = state.service.clone();
    let pending = state.pending.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut pending = pending.lock().map_err(|_| unavailable())?;
        let prepared = pending.as_ref().ok_or_else(|| CommandError {
            code: "stale_preview".into(),
            message: "请先选择并校验备份".into(),
        })?;
        let mut service = service.lock().map_err(|_| unavailable())?;
        let recovery = service
            .restore_backup(prepared, &token)
            .map_err(CommandError::from)?;
        *pending = None;
        let _ = service.cleanup_images();
        Ok(recovery)
    })
    .await
    .map_err(|_| unavailable())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            let directory = app.path().app_local_data_dir()?;
            // Isolated development/UI checks cannot alter the normal user's menu.
            #[cfg(debug_assertions)]
            let directory = std::env::var_os("SWEETHOME_DATA_DIR")
                .map(std::path::PathBuf::from)
                .unwrap_or(directory);
            #[cfg(debug_assertions)]
            let builtin_source =
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../content/images");
            #[cfg(not(debug_assertions))]
            let builtin_source = std::env::current_exe()?;
            match MenuService::open(directory) {
                Ok(service) => {
                    app.manage(AppState {
                        service: Arc::new(Mutex::new(service)),
                        pending: Arc::new(Mutex::new(None)),
                        builtin_source: Some(builtin_source),
                    });
                }
                Err(error) => {
                    let handle = app.handle().clone();
                    app.dialog()
                        .message(error.to_string())
                        .title("无法读取本地菜单")
                        .show(move |_| handle.exit(1));
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            menu_request,
            export_meal_records,
            export_backup,
            inspect_backup,
            restore_backup,
            copy_text
        ])
        .run(tauri::generate_context!())
        .expect("无法启动家的菜单，请检查应用数据目录和数据库版本");
}

#[tauri::command]
fn copy_text(app: tauri::AppHandle, text: String) -> Result<(), CommandError> {
    app.clipboard().write_text(text).map_err(|_| CommandError {
        code: "clipboard".into(),
        message: "复制失败，可选中文字手动复制".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ipc_uses_real_service_database_and_structured_errors() {
        let directory = tempfile::tempdir().unwrap();
        let service = Arc::new(Mutex::new(MenuService::open(directory.path()).unwrap()));
        let app = tauri::test::mock_builder()
            .manage(AppState {
                service: service.clone(),
                pending: Arc::new(Mutex::new(None)),
                builtin_source: None,
            })
            .invoke_handler(tauri::generate_handler![menu_request])
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let call = |request: Value| {
            tauri::test::get_ipc_response(
                &webview,
                tauri::webview::InvokeRequest {
                    cmd: "menu_request".into(),
                    callback: tauri::ipc::CallbackFn(0),
                    error: tauri::ipc::CallbackFn(1),
                    url: "http://tauri.localhost".parse().unwrap(),
                    body: tauri::ipc::InvokeBody::Json(json!({"request":request})),
                    headers: Default::default(),
                    invoke_key: tauri::test::INVOKE_KEY.into(),
                },
            )
            .map(|body| body.deserialize::<Value>().unwrap())
        };
        assert_eq!(
            call(json!({"action":"snapshot"})).unwrap()["ingredients"]
                .as_array()
                .unwrap()
                .len(),
            20
        );
        let input = json!({"id":null,"name":"IPC 菜品","image":null,"cooking":1,"preparation":2,"minutes":20,"categoryId":null,"allowDuplicate":false,"rows":[{"ingredientId":1,"quantity":"0.123456","note":"少许","optional":false}]});
        let id = call(json!({"action":"save_dish","input":input})).unwrap();
        assert_eq!(
            call(json!({"action":"snapshot"})).unwrap()["dishIngredients"][0]["quantity"],
            "0.123456"
        );
        let persisted = MenuService::open(directory.path())
            .unwrap()
            .snapshot()
            .unwrap();
        assert_eq!(persisted.dishes[0].name, "IPC 菜品");
        let group =
            call(json!({"action":"save_group","entity":"dish_group","id":null,"name":"IPC 大组"}))
                .unwrap();
        let child = call(
            json!({"action":"save_subcategory","id":null,"name":"IPC 子分类","groupId":group}),
        )
        .unwrap();
        let preview = call(json!({"action":"preview_management","operation":{"entity":"dish","action":"move","ids":[id.clone()],"targetId":child,"mergeMatching":false}})).unwrap();
        assert!(call(json!({"action":"snapshot"})).unwrap()["dishes"][0]["categoryId"].is_null());
        call(json!({"action":"execute_management","preview":preview})).unwrap();
        assert_eq!(
            call(json!({"action":"snapshot"})).unwrap()["dishes"][0]["categoryId"],
            child
        );
        let mut invalid = input.clone();
        invalid["rows"][0]["quantity"] = json!("0");
        assert_eq!(
            call(json!({"action":"save_dish","input":invalid})).unwrap_err()["code"],
            "validation"
        );
        let summary = call(json!({"action":"summarize","ids":[id.clone(),id.clone()]})).unwrap();
        assert!(summary["text"].as_str().unwrap().contains("0.123456 个"));
        let recorded = call(json!({"action":"save_meal_record","date":"2026-11-30","entries":[{"id":null,"dishId":id}]})).unwrap();
        assert_eq!(recorded[0]["name"], "IPC 菜品");
        assert_eq!(
            call(json!({"action":"meal_dates"})).unwrap(),
            json!(["2026-11-30"])
        );
        assert_eq!(
            call(json!({"action":"save_meal_record","date":"2026-02-29","entries":[]}))
                .unwrap_err()["code"],
            "validation"
        );
        call(json!({"action":"delete_dish","id":id})).unwrap();
        let history =
            call(json!({"action":"meal_records","start":"2026-11-30","end":"2026-11-30"})).unwrap();
        assert_eq!(history[0]["name"], "IPC 菜品");
        assert!(history[0]["dishId"].is_null());
        assert!(call(json!({"action":"snapshot"})).unwrap()["dishes"]
            .as_array()
            .unwrap()
            .is_empty());
    }
}
