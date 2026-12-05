//! Settings of updating AnyBot (FR-set-26).

use super::{Group, Scope, SettingDef, SettingError, SettingKind};

/// Empty (no update source: nothing is checked, nothing connects out), or an `http(s)://` address.
fn source(s: &str) -> Result<(), SettingError> {
    let one_line = !s.contains(['\n', '\r', '\0', ' ']);
    if s.is_empty() || (one_line && (s.starts_with("https://") || s.starts_with("http://"))) {
        Ok(())
    } else {
        Err(SettingError::BadText("update_source_bad"))
    }
}

pub(super) static DEFS: &[SettingDef] = &[
    SettingDef {
        key: "update.auto_check",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Bool { default: true },
        internal: false,
    },
    // where releases are published: `latest.json` and its signature live there
    SettingDef {
        key: "update.source",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Text {
            default: "",
            validate: source,
        },
        internal: true,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_source_is_empty_or_a_web_address() {
        assert!(source("").is_ok());
        assert!(source("https://example.com/anybot/").is_ok());
        assert!(source("http://127.0.0.1:9000").is_ok());
        assert!(source("ftp://x").is_err());
        assert!(source("https://a b").is_err());
        assert!(source("/tmp/x").is_err());
    }
}
