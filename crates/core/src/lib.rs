//! Domain types and the settings list.

mod agents;
mod bots;
mod catalog;
mod coded;
mod events;
mod face;
mod gate;
mod sandbox;
mod settings;

pub use agents::{AGENTS, AgentKind, agent_kind};
pub use bots::{
    BotTemplate, DESCRIPTION_MAX, INSTRUCTIONS_MAX, NAME_MAX, TEMPLATES, THINKING_LEVELS,
    check_bot_text, check_model_entry, template,
};
pub use catalog::{Lang, render, render_coded, text};
pub use coded::{CODED_PREFIX, coded, decode, flat};
pub use events::{
    EVENTS, EventDef, EventError, Field, Need, Ty, check_event, event_def, events_ts,
};
pub use face::{
    ACCESSORIES, COLORS, EYES, Face, FaceError, MOUTHS, PATTERNS, SHAPES, SLOTS, STATES,
    face_from_name,
};

pub use gate::{CATEGORIES, Mode, RESULTS, check_rule};
pub use sandbox::{SandboxRules, expand_pattern, glob_match, name_match};
pub use settings::{
    CUT_SETTINGS, Group, SETTINGS, Scope, SettingDef, SettingError, SettingKind, find, validate,
};

/// Product name shown to users.
pub const PRODUCT_NAME: &str = "AnyBot";
