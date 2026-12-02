//! Settings of Bot behaviour: tools, permission mode, threads, context and memory.

use super::{Group, Scope, SettingDef, SettingKind, any_text};

pub(super) static DEFS: &[SettingDef] = &[
    SettingDef {
        key: "bot.max_steps",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Int {
            min: 1,
            max: 100_000,
            default: 8000,
        },
    },
    SettingDef {
        key: "bot.tools.files",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Bool { default: false },
    },
    SettingDef {
        key: "bot.work_dir",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Text {
            default: "",
            validate: any_text,
        },
    },
    SettingDef {
        key: "bot.tools.browser",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Bool { default: false },
    },
    SettingDef {
        key: "bot.tools.screen",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Bool { default: false },
    },
    SettingDef {
        key: "bot.permission_mode",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Choice {
            options: &["ask_all", "rules", "allow_all"],
            default: "rules",
        },
    },
    SettingDef {
        key: "bot.max_threads",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Int {
            min: 1,
            max: 10,
            default: 3,
        },
    },
    SettingDef {
        key: "bot.stuck_action",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Choice {
            options: &["ask", "switch", "stop"],
            default: "ask",
        },
    },
    SettingDef {
        key: "bot.stuck_count",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Int {
            min: 2,
            max: 20,
            default: 3,
        },
    },
    SettingDef {
        key: "bot.summary_start_pct",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Int {
            min: 10,
            max: 95,
            default: 50,
        },
    },
    SettingDef {
        key: "bot.summary_stop_pct",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Int {
            min: 20,
            max: 99,
            default: 85,
        },
    },
    SettingDef {
        key: "bot.keep_messages",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Int {
            min: 2,
            max: 50,
            default: 6,
        },
    },
    SettingDef {
        key: "bot.context_tokens",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Int {
            min: 4000,
            max: 10000000,
            default: 128000,
        },
    },
    SettingDef {
        key: "bot.summary_model",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Text {
            default: "",
            validate: any_text,
        },
    },
    SettingDef {
        key: "bot.memory_curate",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Bool { default: true },
    },
    SettingDef {
        key: "bot.post_check",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Bool { default: false },
    },
];
