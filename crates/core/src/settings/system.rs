//! Settings of the server and the permission gate.

use super::{Group, Scope, SettingDef, SettingKind};

pub(super) static DEFS: &[SettingDef] = &[
    SettingDef {
        key: "server.port",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Int {
            min: 1024,
            max: 65535,
            default: 7700,
        },
        internal: false,
    },
    SettingDef {
        key: "server.bind",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Choice {
            options: &["0.0.0.0", "127.0.0.1"],
            default: "0.0.0.0",
        },
        internal: false,
    },
    SettingDef {
        key: "server.https",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Bool { default: false },
        internal: false,
    },
    SettingDef {
        key: "gate.ask_timeout_min",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Int {
            min: 1,
            max: 1440,
            default: 30,
        },
        internal: true,
    },
];
