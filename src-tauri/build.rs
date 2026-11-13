fn main() {
    // Embed the same Common Controls dependency through the linker for every
    // executable, including the lib test harness. Avoid a second MANIFEST
    // resource from tauri-build on binary/test targets.
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest()),
    )
    .expect("Tauri build configuration failed");
    // Unit-test executables also link the native dialog implementation, whose
    // TaskDialogIndirect import requires Common Controls v6 before main runs.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'");
    }
}
