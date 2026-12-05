//! Settings of the daily backup (FR-set-22).

use super::{Group, Scope, SettingDef, SettingError, SettingKind};

/// `HH:MM` on a 24-hour clock.
fn clock_time(s: &str) -> Result<(), SettingError> {
    let ok = s.len() == 5
        && s.as_bytes()[2] == b':'
        && s[..2].parse::<u8>().is_ok_and(|h| h < 24)
        && s[3..].parse::<u8>().is_ok_and(|m| m < 60)
        && s.is_char_boundary(2);
    if ok {
        Ok(())
    } else {
        Err(SettingError::BadText("backup_time_bad"))
    }
}

/// Empty (the data folder's `backups/`), or a whole path on one line.
fn folder(s: &str) -> Result<(), SettingError> {
    if s.is_empty() || (s.starts_with('/') && !s.contains(['\n', '\r', '\0'])) {
        Ok(())
    } else {
        Err(SettingError::BadText("backup_dir_bad"))
    }
}

pub(super) static DEFS: &[SettingDef] = &[
    SettingDef {
        key: "backup.auto",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Bool { default: true },
        internal: false,
    },
    SettingDef {
        key: "backup.time",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Text {
            default: "04:00",
            validate: clock_time,
        },
        internal: false,
    },
    SettingDef {
        key: "backup.dir",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Text {
            default: "",
            validate: folder,
        },
        internal: false,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    // FR-set-22
    #[test]
    fn times_and_folders() {
        for ok in ["04:00", "00:00", "23:59"] {
            assert!(clock_time(ok).is_ok(), "{ok}");
        }
        for bad in ["4:00", "24:00", "12:60", "ab:cd", "04-00", "", "時間時"] {
            assert!(clock_time(bad).is_err(), "{bad}");
        }
        assert!(folder("").is_ok());
        assert!(folder("/mnt/nas/anybot").is_ok());
        assert!(folder("backups").is_err());
        assert!(folder("/a\nb").is_err());
    }
}
