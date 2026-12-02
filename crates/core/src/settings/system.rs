//! Settings of the server, the system, provider time limits and the permission gate.

use super::{Group, Scope, SettingDef, SettingError, SettingKind};

fn check_timezone(s: &str) -> Result<(), SettingError> {
    if s.is_empty() || s.parse::<chrono_tz::Tz>().is_ok() {
        Ok(())
    } else {
        Err(SettingError::BadTimezone)
    }
}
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
    },
    SettingDef {
        key: "server.bind",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Choice {
            options: &["0.0.0.0", "127.0.0.1"],
            default: "0.0.0.0",
        },
    },
    SettingDef {
        key: "server.https",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Bool { default: false },
    },
    SettingDef {
        key: "system.timezone",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Text {
            default: "",
            validate: check_timezone,
        },
    },
    SettingDef {
        key: "provider.connect_timeout_s",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Int {
            min: 1,
            max: 600,
            default: 15,
        },
    },
    SettingDef {
        key: "provider.first_token_timeout_s",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Int {
            min: 1,
            max: 3600,
            default: 120,
        },
    },
    SettingDef {
        key: "provider.idle_timeout_s",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Int {
            min: 1,
            max: 3600,
            default: 35,
        },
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
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timezone_must_be_empty_or_known() {
        assert_eq!(check_timezone(""), Ok(()));
        assert_eq!(check_timezone("Asia/Taipei"), Ok(()));
        assert_eq!(check_timezone("Mars/Base"), Err(SettingError::BadTimezone));
    }
}
