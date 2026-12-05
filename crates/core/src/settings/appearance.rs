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
        internal: false,
    },
    SettingDef {
        key: "appearance.accent",
        group: Group::Appearance,
        scope: Scope::Device,
        kind: SettingKind::Choice {
            options: &[
                "clay", "indigo", "moss", "teal", "rose", "amber", "slate", "ink",
            ],
            default: "clay",
        },
        internal: false,
    },
    SettingDef {
        key: "appearance.density",
        group: Group::Appearance,
        scope: Scope::Device,
        kind: SettingKind::Choice {
            options: &["loose", "compact"],
            default: "loose",
        },
        internal: false,
    },
    SettingDef {
        key: "appearance.chat",
        group: Group::Appearance,
        scope: Scope::Device,
        kind: SettingKind::Choice {
            options: &["quiet", "bot"],
            default: "quiet",
        },
        internal: false,
    },
    SettingDef {
        key: "appearance.language",
        group: Group::Appearance,
        scope: Scope::Device,
        kind: SettingKind::Choice {
            options: &["zh-TW", "en"],
            default: "zh-TW",
        },
        internal: false,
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
        internal: true,
    },
];
