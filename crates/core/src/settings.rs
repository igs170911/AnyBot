//! The settings registry: every setting is defined here, once.

use serde_json::Value;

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
    /// Short name shown to the user.
    pub label: &'static str,
    /// One-line explanation shown to the user.
    pub help: &'static str,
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
    #[error("沒有這個設定：{0}")]
    UnknownKey(String),
    /// The JSON type does not fit.
    #[error("型別不對：需要{0}")]
    WrongType(&'static str),
    /// Number outside its limits.
    #[error("超出範圍：{min}～{max}")]
    OutOfRange {
        /// Smallest allowed value.
        min: i64,
        /// Largest allowed value.
        max: i64,
    },
    /// Not one of the allowed options.
    #[error("只能選：{0}")]
    NotAnOption(String),
    /// Not a known time zone name.
    #[error("不認得的時區")]
    BadTimezone,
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
        label: "連接埠",
        help: "伺服器監聽的連接埠，改了要重新啟動才生效。",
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
        label: "監聽位址",
        help: "0.0.0.0 讓區網內的裝置連得到；127.0.0.1 只有這台電腦。",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Choice {
            options: &["0.0.0.0", "127.0.0.1"],
            default: "0.0.0.0",
        },
    },
    SettingDef {
        key: "server.https",
        label: "https",
        help: "開啟後同一個連接埠也能用 https；沒開時只能用 http。",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Bool { default: false },
    },
    SettingDef {
        key: "system.timezone",
        label: "時區",
        help: "留空表示跟著這台電腦；否則填 IANA 名稱，例如 Asia/Taipei。",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Text {
            default: "",
            validate: check_timezone,
        },
    },
    SettingDef {
        key: "provider.connect_timeout_s",
        label: "連線等待（秒）",
        help: "連上模型服務最多等幾秒。",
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
        label: "等第一個字（秒）",
        help: "送出問題後最多等幾秒，模型還沒開始回就放棄。",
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
        label: "中途停頓（秒）",
        help: "模型開始回答後，停頓超過幾秒就當作斷線。",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Int {
            min: 1,
            max: 3600,
            default: 35,
        },
    },
    SettingDef {
        key: "appearance.theme",
        label: "外觀",
        help: "淺色、深色，或跟著裝置。",
        group: Group::Appearance,
        scope: Scope::Device,
        kind: SettingKind::Choice {
            options: &["light", "dark", "system"],
            default: "system",
        },
    },
    SettingDef {
        key: "appearance.language",
        label: "介面語言",
        help: "畫面上的字用哪一種語言。Bot 要用什麼語言回答，寫在 Bot 的指示裡。",
        group: Group::Appearance,
        scope: Scope::Device,
        kind: SettingKind::Choice {
            options: &["zh-TW", "en"],
            default: "zh-TW",
        },
    },
    SettingDef {
        key: "bot.max_steps",
        label: "單次最多步數",
        help: "Bot 一次工作最多做幾步，超過就停下來。",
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
        label: "檔案",
        help: "允許 Bot 讀寫電腦上的檔案。",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Bool { default: false },
    },
    SettingDef {
        key: "bot.work_dir",
        label: "work folder",
        help: "Where the Bot reads, writes and runs commands; empty means ~/AnyBot/<Bot name>.",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Text {
            default: "",
            validate: any_text,
        },
    },
    SettingDef {
        key: "files.env_strip",
        label: "env names removed for commands",
        help: "Environment variables whose name contains one of these (comma separated) are removed before a command runs.",
        group: Group::System,
        scope: Scope::System,
        kind: SettingKind::Text {
            default: "_API_KEY,_TOKEN,_SECRET,LD_PRELOAD",
            validate: any_text,
        },
    },
    SettingDef {
        key: "bot.tools.browser",
        label: "瀏覽器",
        help: "允許 Bot 開網頁、查資料。",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Bool { default: false },
    },
    SettingDef {
        key: "bot.tools.screen",
        label: "螢幕",
        help: "允許 Bot 看螢幕、操作滑鼠鍵盤。",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Bool { default: false },
    },
    SettingDef {
        key: "bot.permission_mode",
        label: "權限",
        help: "全部都問、照規則、或全部允許。",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Choice {
            options: &["ask_all", "rules", "allow_all"],
            default: "rules",
        },
    },
    SettingDef {
        key: "bot.max_threads",
        label: "同時對話數",
        help: "同一個 Bot 同時最多進行幾個對話。",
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
        label: "卡住時",
        help: "卡住時（一直重複同樣的動作或錯誤）：問我、自己換方法、或停下。",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Choice {
            options: &["ask", "switch", "stop"],
            default: "ask",
        },
    },
    SettingDef {
        key: "bot.stuck_count",
        label: "卡住判定次數",
        help: "連續幾次呼叫同一個工具、參數一樣，或得到同一種錯誤，就算卡住。",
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
        label: "開始整理的百分比",
        help: "對話用到這個百分比時，在背景開始整理成摘要。",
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
        label: "一定要停下來等的百分比",
        help: "對話用到這個百分比而摘要還沒好，就停下來等。",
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
        label: "保留原文的訊息數",
        help: "整理時，最近這幾則訊息永遠保留原文。",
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
        label: "模型可讀長度（token）",
        help: "用來算「對話長度」的百分比；填模型一次能讀的長度。",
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
        label: "摘要用的模型",
        help: "整理長對話時用的模型；留空表示跟 Bot 一樣。",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Text {
            default: "",
            validate: any_text,
        },
    },
    SettingDef {
        key: "bot.memory_curate",
        label: "整理記憶",
        help: "對話結束後讓 Bot 自己整理要記住的事。",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Bool { default: true },
    },
    SettingDef {
        key: "bot.post_check",
        label: "事後檢查",
        help: "做完後再檢查一次結果。",
        group: Group::Bot,
        scope: Scope::Bot,
        kind: SettingKind::Bool { default: false },
    },
];

/// Look a setting up by key.
pub fn find(key: &str) -> Option<&'static SettingDef> {
    SETTINGS.iter().find(|d| d.key == key)
}

impl SettingDef {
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
                let n = value.as_i64().ok_or(SettingError::WrongType("整數"))?;
                if (min..=max).contains(&n) {
                    Ok(())
                } else {
                    Err(SettingError::OutOfRange { min, max })
                }
            }
            SettingKind::Choice { options, .. } => {
                let s = value.as_str().ok_or(SettingError::WrongType("文字"))?;
                if options.contains(&s) {
                    Ok(())
                } else {
                    Err(SettingError::NotAnOption(options.join("、")))
                }
            }
            SettingKind::Text { validate, .. } => {
                validate(value.as_str().ok_or(SettingError::WrongType("文字"))?)
            }
            SettingKind::Bool { .. } => value
                .as_bool()
                .map(|_| ())
                .ok_or(SettingError::WrongType("是或否")),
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
            assert!(!d.label.is_empty() && !d.help.is_empty(), "{}", d.key);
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
