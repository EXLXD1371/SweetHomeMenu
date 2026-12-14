#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "--verify-builtin") {
        let result = if args.len() == 2 {
            std::env::current_exe()
                .map_err(sweethome_core::database::Error::from)
                .and_then(|exe| {
                    sweethome_core::builtin::verify_release(&exe, std::path::Path::new(&args[1]))
                })
        } else {
            Err(sweethome_core::database::Error::Integrity(
                "需要指定尚不存在的验证目录".into(),
            ))
        };
        if let Err(error) = result {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    sweethome_menu_app_lib::run()
}
