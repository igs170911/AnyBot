//! Domain types and the settings list.

mod settings;

pub use settings::{Group, SETTINGS, Scope, SettingDef, SettingError, SettingKind, find, validate};

/// Product name shown to users.
pub const PRODUCT_NAME: &str = "AnyBot";
