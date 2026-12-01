//! Domain types and the settings list.

mod agents;
mod bots;
mod settings;

pub use agents::{AGENTS, AgentKind, agent_kind};
pub use bots::{
    ACCESSORIES, BotTemplate, COLORS, Face, FaceError, SHAPES, TEMPLATES, face_from_name, template,
};

pub use settings::{Group, SETTINGS, Scope, SettingDef, SettingError, SettingKind, find, validate};

/// Product name shown to users.
pub const PRODUCT_NAME: &str = "AnyBot";
