//! Settings of Bot behaviour: tools, permission mode, work folder and step limit.

use super::{Group, Scope, SettingDef, SettingKind, any_text};
use crate::limits::{TURN_MAX_STEPS_DEFAULT, TURN_MAX_STEPS_MAX, TURN_MAX_STEPS_MIN};

pub(super) static DEFS: &[SettingDef] = &[
    SettingDef {
        key: "bot.max_steps",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Int {
            min: TURN_MAX_STEPS_MIN,
            max: TURN_MAX_STEPS_MAX,
            default: TURN_MAX_STEPS_DEFAULT,
        },
        internal: false,
    },
    SettingDef {
        key: "bot.tools.files",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Bool { default: false },
        internal: false,
    },
    SettingDef {
        key: "bot.work_dir",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Text {
            default: "",
            validate: any_text,
        },
        internal: false,
    },
    // The machines besides the host this Bot may use (JSON list of machine refs) and where a
    // conversation starts; the Bot page has its own row for them.
    SettingDef {
        key: "bot.machines",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Text {
            default: "[]",
            validate: any_text,
        },
        internal: false,
    },
    SettingDef {
        key: "bot.machine_default",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Text {
            default: "host",
            validate: any_text,
        },
        internal: false,
    },
    // Changing AnyBot itself (the `anybot` tool); off until the user turns it on for a Bot.
    SettingDef {
        key: "bot.tools.manage",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Bool { default: false },
        internal: false,
    },
    SettingDef {
        key: "bot.tools.browser",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Bool { default: true },
        internal: false,
    },
    // The screen tool, on for every Bot like the browser (使用者 12-04: no switch; the
    // gate keeps it safe: looking is allowed, clicking and typing ask first).
    SettingDef {
        key: "bot.tools.screen",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Bool { default: true },
        internal: true,
    },
    SettingDef {
        key: "bot.permission_mode",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Choice {
            options: &["ask_all", "rules", "allow_all"],
            default: "rules",
        },
        internal: false,
    },
    SettingDef {
        key: "bot.skills.mode",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Choice {
            options: &["all", "selected"],
            default: "all",
        },
        internal: false,
    },
    SettingDef {
        key: "bot.memory.curate",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Bool { default: true },
        internal: false,
    },
    SettingDef {
        key: "bot.browser.post_check",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Bool { default: false },
        internal: false,
    },
    SettingDef {
        key: "bot.browser.post_rules",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Text {
            default: "",
            validate: any_text,
        },
        internal: false,
    },
];
