//! Settings of the browser tools (wiki 83 FR-br-24).

use super::{Group, Scope, SettingDef, SettingKind};

// Drawn on the browser card of 管理 › 安全.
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
        internal: false,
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
        internal: false,
    },
    SettingDef {
        key: "browser.close_when_done",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Bool { default: true },
        internal: false,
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
        internal: false,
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
        internal: false,
    },
    // How a Bot gets a browser when the machine has none: `ask` asks on a question card, `download` takes the pinned Chromium, `system` the machine's own Safari or Firefox.
    SettingDef {
        key: "browser.source",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Choice {
            options: &["ask", "download", "system"],
            default: "ask",
        },
        internal: true,
    },
];
