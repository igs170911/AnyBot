//! The settings registry: every setting is defined here, once.

use serde_json::Value;

use crate::catalog::{Lang, render};

mod appearance;
mod backup;
mod bot;
mod browser;
mod files;
mod memory;
mod screen;
mod system;
mod update;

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
    /// Read by code only and not drawn on any manage page; every other
    /// setting is drawn on one (NFR-set-3).
    pub internal: bool,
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
    /// Text a setting's own check refused; the code says why.
    #[error("{}", self.message(Lang::ZhTw))]
    BadText(&'static str),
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
            Self::BadText(code) => (code, vec![]),
        }
    }

    /// The message in `lang`.
    pub fn message(&self, lang: Lang) -> String {
        let (code, params) = self.parts();
        let refs: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
        render(lang, &format!("err.{code}"), &refs)
    }
}

fn any_text(_: &str) -> Result<(), SettingError> {
    Ok(())
}

const AREAS: &[&[SettingDef]] = &[
    system::DEFS,
    backup::DEFS,
    update::DEFS,
    appearance::DEFS,
    bot::DEFS,
    files::DEFS,
    browser::DEFS,
    screen::DEFS,
    memory::DEFS,
];

const COUNT: usize = {
    let mut n = 0;
    let mut a = 0;
    while a < AREAS.len() {
        n += AREAS[a].len();
        a += 1;
    }
    n
};

/// The areas one after another, in one array.
const fn joined() -> [SettingDef; COUNT] {
    let mut out = [AREAS[0][0]; COUNT];
    let (mut n, mut a) = (0, 0);
    while a < AREAS.len() {
        let mut i = 0;
        while i < AREAS[a].len() {
            out[n] = AREAS[a][i];
            n += 1;
            i += 1;
        }
        a += 1;
    }
    out
}

const ALL: [SettingDef; COUNT] = joined();

/// All settings.
pub static SETTINGS: &[SettingDef] = &ALL;

/// Settings cut from the list on 12-04 (wiki 103); their values are internal
/// now. A database drops their stored values (store migration 0031) and a
/// Bot file that still has them is imported without them.
pub static CUT_SETTINGS: &[&str] = &[
    "bot.max_threads",
    "bot.stuck_action",
    "bot.stuck_count",
    "bot.summary_start_pct",
    "bot.summary_stop_pct",
    "bot.keep_messages",
    "bot.context_tokens",
    "bot.summary_model",
    "bot.memory_curate",
    "bot.post_check",
    "provider.connect_timeout_s",
    "provider.first_token_timeout_s",
    "provider.idle_timeout_s",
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

    /// Values this setting must refuse wherever it can be written (settings
    /// page, API, Bot tools, import). The tests of every entry iterate these.
    pub fn refused_values(&self) -> Vec<Value> {
        let mut out = vec![Value::Null, Value::from(vec![1])];
        match self.kind {
            SettingKind::Int { min, max, .. } => {
                out.extend([Value::from("1"), Value::from(1.5), Value::from(true)]);
                out.extend(min.checked_sub(1).map(Value::from));
                out.extend(max.checked_add(1).map(Value::from));
            }
            SettingKind::Choice { .. } => {
                out.extend([
                    Value::from("not-an-option"),
                    Value::from(1),
                    Value::from(true),
                ]);
            }
            SettingKind::Text { .. } => out.extend([Value::from(1), Value::from(true)]),
            SettingKind::Bool { .. } => out.extend([Value::from("true"), Value::from(1)]),
        }
        out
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
mod tests;
