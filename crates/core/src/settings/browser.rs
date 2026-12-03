//! Settings of the browser tools (wiki 83 FR-br-24).

use super::{Group, Scope, SettingDef, SettingKind};

// Drawn on the browser manage page from M3-1.7; internal until that page exists.
pub(super) static DEFS: &[SettingDef] = &[
    SettingDef {
        key: "browser.open_wait_s",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Int {
            min: 1,
            max: 120,
            default: 12,
        },
        internal: true,
    },
    SettingDef {
        key: "browser.max_tabs",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Int {
            min: 1,
            max: 20,
            default: 6,
        },
        internal: true,
    },
    SettingDef {
        key: "browser.close_when_done",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Bool { default: true },
        internal: true,
    },
    SettingDef {
        key: "browser.confirm_s",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Int {
            min: 1,
            max: 60,
            default: 8,
        },
        internal: true,
    },
    SettingDef {
        key: "browser.post_keep_days",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Int {
            min: 1,
            max: 3650,
            default: 60,
        },
        internal: true,
    },
];
