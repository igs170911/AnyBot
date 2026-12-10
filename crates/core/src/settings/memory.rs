//! Settings of the memory's embedding model (FR-mem-10): which model makes the vectors of search by meaning.

use super::{Group, Scope, SettingDef, SettingError, SettingKind};

/// Longest model name taken.
const MODEL_MAX: usize = 200;

fn model_name(s: &str) -> Result<(), SettingError> {
    if s.chars().count() > MODEL_MAX || s.chars().any(char::is_control) {
        Err(SettingError::BadText("embed_model_bad"))
    } else {
        Ok(())
    }
}

/// The three that say where the vectors come from. The key of a remote
/// service is not here: it stays in the model service (the vault) the
/// `provider` setting points at.
pub(super) static DEFS: &[SettingDef] = &[
    SettingDef {
        key: "memory.embed.source",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Choice {
            options: &["builtin", "ollama", "openai"],
            default: "builtin",
        },
        internal: true,
    },
    SettingDef {
        key: "memory.embed.provider",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Int {
            min: 0,
            max: 1_000_000_000,
            default: 0,
        },
        internal: true,
    },
    SettingDef {
        key: "memory.embed.model",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Text {
            default: "",
            validate: model_name,
        },
        internal: true,
    },
];
