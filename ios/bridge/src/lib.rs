//! WebKit never supplies filesystem paths. Swift passes private paths separately.
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    ffi::{c_char, CStr, CString},
    panic::catch_unwind,
    path::Path,
    sync::Mutex,
};
use sweethome_core::{
    backup::{self, PreparedBackup},
    ipc::{execute, CommandError, Request},
    records::{self, ExportFormat},
    service::MenuService,
};

struct State {
    menu: MenuService,
    pending: Option<PreparedBackup>,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);

#[derive(Deserialize)]
#[serde(
    tag = "command",
    content = "args",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum Command {
    MenuRequest {
        request: Request,
    },
    ExportMealRecords {
        start: String,
        end: String,
        format: ExportFormat,
    },
    ExportBackup {},
    ClearPreview {},
    InspectBackup {},
    RestoreBackup {
        token: String,
    },
}
fn fail(code: &str, message: &str) -> CommandError {
    CommandError {
        code: code.into(),
        message: message.into(),
    }
}

impl State {
    fn open(directory: &Path, images: &Path) -> Result<Self, CommandError> {
        let mut menu = MenuService::open(directory)?;
        menu.install_builtin_catalog(images)?;
        Ok(Self {
            menu,
            pending: None,
        })
    }
    fn run(&mut self, cmd: Command, path: &Path) -> Result<Value, CommandError> {
        match cmd {
            Command::MenuRequest { request } => execute(&mut self.menu, request),
            Command::ExportMealRecords { start, end, format } => {
                let bytes = self.menu.meal_export(&start, &end, format)?;
                records::write_export(path, &bytes, format)?;
                Ok(Value::Null)
            }
            Command::ExportBackup {} => {
                self.menu.export_backup(path)?;
                Ok(Value::Null)
            }
            Command::ClearPreview {} => {
                self.pending = None;
                Ok(Value::Null)
            }
            Command::InspectBackup {} => {
                self.pending = None;
                let prepared = backup::prepare(path)?;
                let preview = json!(prepared.preview());
                self.pending = Some(prepared);
                Ok(preview)
            }
            Command::RestoreBackup { token } => {
                let prepared = self
                    .pending
                    .as_ref()
                    .ok_or_else(|| fail("stale_preview", "请先选择并校验备份"))?;
                let recovery = self.menu.restore_backup(prepared, &token)?;
                self.pending = None;
                let _ = self.menu.cleanup_images();
                Ok(json!(recovery))
            }
        }
    }
}

fn respond(result: Result<Value, CommandError>) -> *mut c_char {
    let value = match result {
        Ok(data) => json!({"data":data}),
        Err(error) => json!({"error":error}),
    };
    // JSON escapes embedded NUL characters.
    CString::new(value.to_string()).unwrap().into_raw()
}

/// # Safety
/// All four arguments must be valid NUL-terminated strings for the duration
/// of this call. The returned JSON must be released with shm_free.
#[no_mangle]
pub unsafe extern "C" fn shm_call(
    directory: *const c_char,
    images: *const c_char,
    input: *const c_char,
    file: *const c_char,
) -> *mut c_char {
    let result = catch_unwind(|| {
        let parse = |ptr: *const c_char| {
            unsafe { CStr::from_ptr(ptr) }
                .to_str()
                .map_err(|_| fail("encoding", "路径或请求编码错误"))
        };
        let cmd: Command = serde_json::from_str(parse(input)?)
            .map_err(|_| fail("invalid_request", "请求格式无效"))?;
        let mut slot = STATE
            .lock()
            .map_err(|_| fail("unavailable", "请重新启动应用"))?;
        if slot.is_none() {
            *slot = Some(State::open(
                Path::new(parse(directory)?),
                Path::new(parse(images)?),
            )?);
        }
        slot.as_mut().unwrap().run(cmd, Path::new(parse(file)?))
    })
    .unwrap_or_else(|_| Err(fail("internal", "本地服务异常，请重新启动应用")));
    respond(result)
}

/// # Safety
/// Pass a pointer returned by shm_call exactly once.
#[no_mangle]
pub unsafe extern "C" fn shm_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(unsafe { CString::from_raw(ptr) });
    }
}

#[cfg(test)]
mod tests;
