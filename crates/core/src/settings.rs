//! The settings registry: every setting is defined here, once.

use serde_json::Value;

use crate::catalog::{Lang, render};

/// Who a setting value belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// One value for the whole system.
    System,
    /// Per bot, with a shared default for all bots.
    Bot,
    /// Per device, falling back to the system value.
    Device,
}

/// Section of the settings page a setting is listed under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Server and system-wide behaviour.
    System,
    /// Look and feel.
    Appearance,
    /// Bot behaviour.
    Bot,
}

/// Type of a setting, with its default and limits.
#[derive(Debug, Clone, Copy)]
pub enum SettingKind {
    /// Whole number in `min..=max`.
    Int {
        /// Smallest allowed value.
        min: i64,
        /// Largest allowed value.
        max: i64,
        /// Value used when nothing is set.
        default: i64,
    },
    /// One of a fixed list of strings.
    Choice {
        /// Allowed values.
        options: &'static [&'static str],
        /// Value used when nothing is set.
        default: &'static str,
    },
    /// Free text checked by a validator.
    Text {
        /// Value used when nothing is set.
        default: &'static str,
        /// Returns an error message for unacceptable text.
        validate: fn(&str) -> Result<(), SettingError>,
    },
    /// True or false.
    Bool {
        /// Value used when nothing is set.
        default: bool,
    },
}

/// Definition of one setting.
#[derive(Debug, Clone, Copy)]
pub struct SettingDef {
    /// Stable identifier, e.g. `server.port`.
    pub key: &'static str,
    /// Where it is listed.
    pub group: Group,
    /// Who owns the value.
    pub scope: Scope,
    /// Type, limits and default.
    pub kind: SettingKind,
}

/// Why a value was refused. Messages are meant for the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingError {
    /// No such setting.
    #[error("{}", self.message(Lang::ZhTw))]
    UnknownKey(String),
    /// The JSON type does not fit; `int`, `text` or `bool`.
    #[error("{}", self.message(Lang::ZhTw))]
    WrongType(&'static str),
    /// Number outside its limits.
    #[error("{}", self.message(Lang::ZhTw))]
    OutOfRange {
        /// Smallest allowed value.
        min: i64,
        /// Largest allowed value.
        max: i64,
    },
    /// Not one of the allowed options.
    #[error("{}", self.message(Lang::ZhTw))]
    NotAnOption(String),
    /// Not a known time zone name.
    #[error("{}", self.message(Lang::ZhTw))]
    BadTimezone,
}

impl SettingError {
    /// The code of the API error and its parameters (`err.<code>` in the catalog).
    pub fn parts(&self) -> (&'static str, Vec<(&'static str, String)>) {
        match self {
            Self::UnknownKey(k) => ("setting_unknown", vec![("key", k.clone())]),
            Self::WrongType("int") => ("setting_wrong_int", vec![]),
            Self::WrongType("bool") => ("setting_wrong_bool", vec![]),
            Self::WrongType(_) => ("setting_wrong_text", vec![]),
            Self::OutOfRange { min, max } => (
                "setting_range",
                vec![("min", min.to_string()), ("max", max.to_string())],
            ),
            Self::NotAnOption(o) => ("setting_option", vec![("options", o.clone())]),
            Self::BadTimezone => ("setting_timezone", vec![]),
        }
    }

    /// The message in `lang`.
    pub fn message(&self, lang: Lang) -> String {
        let (code, params) = self.parts();
        let refs: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
        render(lang, &format!("err.{code}"), &refs)
    }
}

fn check_timezone(s: &str) -> Result<(), SettingError> {
    if s.is_empty() || s.parse::<chrono_tz::Tz>().is_ok() {
        Ok(())
    } else {
        Err(SettingError::BadTimezone)
    }
}

fn any_text(_: &str) -> Result<(), SettingError> {
    Ok(())
}

/// All settings.
pub static SETTINGS: &[SettingDef] = &[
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
        key: "files.env_strip",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Text {
            default: "_API_KEY,_TOKEN,_SECRET,LD_PRELOAD",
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

fn catalog_text(lang: Lang, key: &str, field: &str) -> &'static str {
    crate::catalog::lookup(lang, &format!("settings.{key}.{field}")).unwrap_or("")
}

/// Look a setting up by key.
pub fn find(key: &str) -> Option<&'static SettingDef> {
    SETTINGS.iter().find(|d| d.key == key)
}

impl SettingDef {
    /// Short name shown to the user.
    pub fn label(&self, lang: Lang) -> &'static str {
        catalog_text(lang, self.key, "label")
    }

    /// One-line explanation shown to the user.
    pub fn help(&self, lang: Lang) -> &'static str {
        catalog_text(lang, self.key, "help")
    }

    /// The value used when nothing is set.
    pub fn default_value(&self) -> Value {
        match self.kind {
            SettingKind::Int { default, .. } => Value::from(default),
            SettingKind::Choice { default, .. } | SettingKind::Text { default, .. } => {
                Value::from(default)
            }
            SettingKind::Bool { default } => Value::from(default),
        }
    }

    /// Check `value` against the type and limits.
    pub fn check(&self, value: &Value) -> Result<(), SettingError> {
        match self.kind {
            SettingKind::Int { min, max, .. } => {
                let n = value.as_i64().ok_or(SettingError::WrongType("int"))?;
                if (min..=max).contains(&n) {
                    Ok(())
                } else {
                    Err(SettingError::OutOfRange { min, max })
                }
            }
            SettingKind::Choice { options, .. } => {
                let s = value.as_str().ok_or(SettingError::WrongType("text"))?;
                if options.contains(&s) {
                    Ok(())
                } else {
                    Err(SettingError::NotAnOption(options.join("、")))
                }
            }
            SettingKind::Text { validate, .. } => {
                validate(value.as_str().ok_or(SettingError::WrongType("text"))?)
            }
            SettingKind::Bool { .. } => value
                .as_bool()
                .map(|_| ())
                .ok_or(SettingError::WrongType("bool")),
        }
    }
}

/// Check a value for the setting `key`.
pub fn validate(key: &str, value: &Value) -> Result<(), SettingError> {
    find(key)
        .ok_or_else(|| SettingError::UnknownKey(key.to_owned()))?
        .check(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_setting_has_default_and_label() {
        let mut seen = std::collections::HashSet::new();
        for d in SETTINGS {
            assert!(seen.insert(d.key), "duplicate key {}", d.key);
            for lang in [Lang::ZhTw, Lang::En] {
                assert!(
                    !d.label(lang).is_empty() && !d.help(lang).is_empty(),
                    "{}",
                    d.key
                );
            }
            assert_eq!(validate(d.key, &d.default_value()), Ok(()), "{}", d.key);
        }
    }

    #[test]
    fn permission_mode_is_validated() {
        for ok in ["ask_all", "rules", "allow_all"] {
            assert_eq!(validate("bot.permission_mode", &json!(ok)), Ok(()));
        }
        assert!(validate("bot.permission_mode", &json!("yolo")).is_err());
        assert!(validate("bot.permission_mode", &json!(1)).is_err());
        assert!(validate("bot.max_threads", &json!(0)).is_err());
        assert!(validate("bot.max_threads", &json!(11)).is_err());
        assert_eq!(validate("bot.max_threads", &json!(10)), Ok(()));
        assert!(validate("bot.stuck_action", &json!("ask")).is_ok());
        assert!(validate("bot.tools.files", &json!("yes")).is_err());
    }

    #[test]
    fn messages_are_readable() {
        assert_eq!(
            validate("server.port", &json!(80)).unwrap_err().to_string(),
            "超出範圍：1024～65535"
        );
        assert_eq!(
            validate("system.timezone", &json!("Mars/Base"))
                .unwrap_err()
                .to_string(),
            "不認得的時區"
        );
        assert_eq!(validate("system.timezone", &json!("Asia/Taipei")), Ok(()));
        assert!(validate("server.port", &json!("80")).is_err());
        assert!(validate("nope", &json!(1)).is_err());
    }
}
