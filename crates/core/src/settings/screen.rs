//! Settings of the screen tool (wiki 84 FR-scr-4).

use super::{Group, Scope, SettingDef, SettingKind};

pub(super) static DEFS: &[SettingDef] = &[SettingDef {
    key: "screen.mask_sensitive",
    group: Group::System,
    scope: Scope::System,
    kind: SettingKind::Bool { default: true },
    internal: false,
}];
