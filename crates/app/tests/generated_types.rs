//! The web's generated TypeScript matches the Rust definitions; run
//! `make gen-types` after changing an event format or a chat API struct.

use std::path::Path;

#[test]
fn generated_typescript_is_up_to_date() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(anybot_server::GENERATED_TS_DIR);
    for (name, want) in anybot_server::generated_ts() {
        let got = std::fs::read_to_string(dir.join(name)).unwrap_or_default();
        assert!(
            got == want,
            "{}/{name} is out of date: run `make gen-types`",
            anybot_server::GENERATED_TS_DIR
        );
    }
}

// FR-set-32
#[test]
fn the_installers_list_is_the_programs_list() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../install.sh");
    let script = std::fs::read_to_string(path).unwrap();
    assert_eq!(
        anybot_core::needs::with_shell_block(&script).as_deref(),
        Some(script.as_str()),
        "install.sh's needs are out of date: run `make gen-types`"
    );
}
