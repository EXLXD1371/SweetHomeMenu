use super::*;
use std::path::PathBuf;

#[test]
fn bridge_rejects_unknown_commands_before_opening_database() {
    let empty = CString::default();
    let command = CString::new(r#"{"command":"shell","args":{}}"#).unwrap();
    unsafe {
        let p = shm_call(
            empty.as_ptr(),
            empty.as_ptr(),
            command.as_ptr(),
            empty.as_ptr(),
        );
        let error: Value = serde_json::from_slice(CStr::from_ptr(p).to_bytes()).unwrap();
        shm_free(p);
        assert_eq!(error["error"]["code"], "invalid_request");
    }
}

#[test]
#[ignore = "imports all bundled photos and writes a full backup; run in release mode"]
fn real_catalog_and_backup_via_c_abi() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("data");
    let images = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/images");
    let db = CString::new(root.to_str().unwrap()).unwrap();
    let art = CString::new(images.to_str().unwrap()).unwrap();
    let call = |body: Value, path: &str| {
        let request = CString::new(body.to_string()).unwrap();
        let file = CString::new(tmp.path().join(path).to_str().unwrap()).unwrap();
        unsafe {
            let p = shm_call(db.as_ptr(), art.as_ptr(), request.as_ptr(), file.as_ptr());
            let reply: Value = serde_json::from_slice(CStr::from_ptr(p).to_bytes()).unwrap();
            shm_free(p);
            reply
        }
    };
    let command = |cmd: &str, args: Value, path: &str| {
        let reply = call(json!({"command":cmd,"args":args}), path);
        assert!(reply.get("error").is_none(), "{}", reply["error"]);
        reply["data"].clone()
    };
    let menu = |req: Value| command("menu_request", json!({"request":req}), "");
    let snapshot = menu(json!({"action":"snapshot"}));
    let dishes = snapshot["dishes"].as_array().unwrap();
    assert_eq!(dishes.len(), 663);
    let id = &dishes[0]["id"];
    let reference = &dishes[0]["image"];
    for action in ["read_thumbnail", "read_image"] {
        let data = menu(json!({"action":action,"reference":reference}));
        assert!(data.as_str().unwrap().starts_with("data:image/"));
    }
    let summary = menu(json!({"action":"summarize","ids":[id,id]}));
    assert!(!summary["text"].as_str().unwrap().is_empty());
    let date = "2026-10-09";
    menu(json!({"action":"save_meal_record","date":date,"entries":[{"id":null,"dishId":id}]}));
    *STATE.lock().unwrap() = None; // reopen storage like a cold launch
    assert_eq!(menu(json!({"action":"meal_dates"})), json!([date]));
    for (format, file) in [
        ("txt", "a.txt"),
        ("markdown", "a.md"),
        ("csv", "a.csv"),
        ("xlsx", "a.xlsx"),
    ] {
        command(
            "export_meal_records",
            json!({"start":date,"end":date,"format":format}),
            file,
        );
        assert!(tmp.path().join(file).metadata().unwrap().len() > 0);
    }
    let saved = menu(json!({"action":"snapshot"}));
    let archive = "test.shmenu";
    command("export_backup", json!({}), archive);
    let preview = command("inspect_backup", json!({}), archive);
    assert_eq!(preview["dishes"], 663);
    assert_eq!(preview["mealRecords"], 1);
    let bad = call(
        json!({"command":"restore_backup","args":{"token":"bad"}}),
        "",
    );
    assert_eq!(bad["error"]["code"], "stale_preview");
    menu(json!({"action":"save_meal_record","date":date,"entries":[]}));
    assert_eq!(menu(json!({"action":"meal_dates"})), json!([]));
    let recovery = command("restore_backup", json!({"token":preview["token"]}), "");
    assert!(Path::new(recovery.as_str().unwrap()).is_file());
    assert_eq!(menu(json!({"action":"meal_dates"})), json!([date]));
    assert!(
        menu(json!({"action":"snapshot"})) == saved,
        "restored snapshot must match export time"
    );
    *STATE.lock().unwrap() = None;
}
