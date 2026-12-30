//! Domain types and the settings list.

mod agents;
mod bots;
pub mod capabilities;
mod catalog;
mod chinese;
mod coded;
mod events;
pub mod evidence;
pub mod evolution;
mod face;
mod gate;
pub mod limits;
pub mod links;
mod looks;
pub mod needs;
pub mod note_revision;
pub mod op_state;
pub mod risk;
mod rules;
mod sandbox;
mod settings;
pub mod steps;
pub mod tool_error;
mod zone;

pub use agents::{
    AGENTS, AgentKind, CONTEXT_WINDOW, agent_kind, model_context_window, model_tidy_window,
};
pub use bots::{
    BotTemplate, DESCRIPTION_MAX, INSTRUCTIONS_MAX, NAME_MAX, TEMPLATES, THINKING_LEVELS,
    check_bot_text, check_model_entry, template,
};
pub use catalog::{Lang, render, render_coded, text};
pub use chinese::{has_simplified, to_taiwan, to_traditional};
pub use coded::{CODED_PREFIX, coded, decode, flat};
pub use events::{
    EVENTS, EventDef, EventError, Field, Need, Ty, check_event, event_def, events_ts,
};
pub use face::{
    ACCESSORIES, COLORS, EYES, Face, FaceError, MOUTHS, PATTERNS, SHAPES, SLOTS, STATES,
    face_from_name,
};

pub use gate::{CATEGORIES, Mode, RESULTS, check_rule};
pub use looks::{REVIEW_TOOLS, can_look, only_looks, plan_allows};
pub use rules::{
    Applied, CONDITIONS, CheckRecord, CheckStatus, Ctx, EffectKind, EffectRecord, EvidenceRef,
    FIXABLE, HOWS, Hit, Ledger, MAX_MODEL_ASKS, MAX_RETRIES, ObservationStatus, OpenChange, PHASES,
    Run, Stream, TaskAssessment, TextRule, VERIFY_HINT, apply, assess_turn, check_text_rule,
    model_question, model_says_yes, open_changes, passes_case, rewrite_hint, unverified,
    wants_simplified,
};
pub use sandbox::{
    CASE_INSENSITIVE_FS, SandboxRules, expand_pattern, glob_match, name_match, path_text, slashed,
};
pub use settings::{
    CUT_SETTINGS, Group, SETTINGS, Scope, SettingDef, SettingError, SettingKind, find, validate,
};
pub use zone::Zone;

/// Product name shown to users.
pub const PRODUCT_NAME: &str = "AnyBot";
