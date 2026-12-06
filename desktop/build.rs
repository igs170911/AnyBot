//! Generates the Tauri context (config, icons) and the permission for the one
//! command the host's page may call (`notify`).

fn main() {
    let attrs = tauri_build::Attributes::new()
        .app_manifest(tauri_build::AppManifest::new().commands(&["notify"]));
    if let Err(e) = tauri_build::try_build(attrs) {
        println!("cargo::error={e}");
    }
}
