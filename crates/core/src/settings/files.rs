//! Settings of the file and command tools.

use super::{Group, Scope, SettingDef, SettingKind, any_text};

pub(super) static DEFS: &[SettingDef] = &[
    SettingDef {
        key: "files.env_strip",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Text {
            default: "_API_KEY,_TOKEN,_SECRET,LD_PRELOAD",
            validate: any_text,
        },
        internal: true,
    },
    // The program that turns Office files into PDF: empty looks for LibreOffice in the usual places, `off` never converts.
    SettingDef {
        key: "files.office_command",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Text {
            default: "",
            validate: any_text,
        },
        internal: true,
    },
    SettingDef {
        key: "files.max_mb",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Int {
            min: 1,
            max: 1000,
            default: 50,
        },
        internal: false,
    },
    SettingDef {
        key: "files.temp_keep_hours",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Int {
            min: 0,
            max: 720,
            default: 0,
        },
        internal: false,
    },
];
