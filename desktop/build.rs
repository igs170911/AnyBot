//! Generates the Tauri context (config, icons) at build time.

fn main() {
    if let Err(e) = tauri_build::try_build(tauri_build::Attributes::new()) {
        println!("cargo::error={e}");
    }
}
