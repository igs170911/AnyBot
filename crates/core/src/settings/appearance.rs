//! Settings of the look and language.

use super::{Group, Scope, SettingDef, SettingKind};

pub(super) static DEFS: &[SettingDef] = &[
    SettingDef {
        key: "appearance.theme",
        group: Group::Appearance,
        scope: Scope::Device,
        kind: SettingKind::Choice {
            options: &["light", "dark", "system"],
            default: "system",
        },
    },
    SettingDef {
        key: "appearance.language",
        group: Group::Appearance,
        scope: Scope::Device,
        kind: SettingKind::Choice {
            options: &["zh-TW", "en"],
            default: "zh-TW",
        },
    },
    SettingDef {
        key: "device.last_bot",
        group: Group::Appearance,
        scope: Scope::Device,
        kind: SettingKind::Int {
            min: 0,
            max: 1_000_000_000,
            default: 0,
        },
    },
];
