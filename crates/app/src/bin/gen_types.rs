//! `make gen-types`: write the web's generated TypeScript (event bodies and
//! chat API types) from the Rust definitions, and the list of what AnyBot needs
//! into `install.sh`. `crates/app/tests/generated_types.rs`
//! fails when the files are out of date.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(anybot_server::GENERATED_TS_DIR);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("cannot create {}: {e}", dir.display());
        return ExitCode::FAILURE;
    }
    for (name, text) in anybot_server::generated_ts() {
        let path = dir.join(name);
        if let Err(e) = std::fs::write(&path, text) {
            eprintln!("cannot write {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
        println!("wrote {}", path.display());
    }
    // the list of what AnyBot needs, as install.sh reads it (FR-set-32)
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../install.sh");
    let new = std::fs::read_to_string(&script)
        .ok()
        .and_then(|s| anybot_core::needs::with_shell_block(&s));
    match new.map(|text| std::fs::write(&script, text)) {
        Some(Ok(())) => println!("wrote {}", script.display()),
        _ => {
            eprintln!("cannot write the needs into {}", script.display());
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
