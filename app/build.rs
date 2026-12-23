fn main() {
    println!("cargo:rerun-if-env-changed=BONGODEX_ORIGIN");
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
        "status",
        "begin",
        "start_link",
        "open_link_page",
        "open_page",
        "finish_setup",
        "set_paused",
        "set_autostart",
        "unlink",
    ])))
    .expect("the app configuration is valid");
}
