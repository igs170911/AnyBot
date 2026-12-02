//! Secrets as the 管理 page sees them: add, change, list (never the value), delete, and the audited use by a Bot.

use serde_json::Value;

mod read;
mod reveal;
mod write;

pub(in crate::secrets) use write::log;

/// What a secret is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A provider or MCP key; only AnyBot itself uses it.
    ServiceKey,
    /// Website login: sites, user name, password, optional two-step secret.
    Login,
    /// Payment card.
    Card,
    /// Contact details.
    Contact,
    /// A token a command may be given, such as `GITHUB_TOKEN`.
    CommandKey,
}

impl Kind {
    /// The name stored in the database and used by the API.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ServiceKey => "service_key",
            Self::Login => "login",
            Self::Card => "card",
            Self::Contact => "contact",
            Self::CommandKey => "command_key",
        }
    }

    /// The kind called `text`, if there is one.
    pub fn parse(text: &str) -> Option<Self> {
        [
            Self::ServiceKey,
            Self::Login,
            Self::Card,
            Self::Contact,
            Self::CommandKey,
        ]
        .into_iter()
        .find(|k| k.as_str() == text)
    }

    /// Whether the value is a set of fields (JSON) rather than one string.
    pub fn is_structured(self) -> bool {
        matches!(self, Self::Login | Self::Card | Self::Contact)
    }
}

/// A secret to add.
#[derive(Debug, Clone)]
pub struct NewSecret {
    /// What it is.
    pub kind: Kind,
    /// Shown in lists and used in `{{secret:name}}`.
    pub name: String,
    /// Environment variable of a command key.
    pub env_name: Option<String>,
    /// Text for the Bot, such as what it is for.
    pub hint: String,
    /// Bots that may use it (command keys only).
    pub bots: Vec<i64>,
    /// The value. Never stored or logged as is. For a login, card or contact
    /// it is the JSON text of its fields (see `kinds`).
    pub value: String,
}

/// Changes to a secret; `None` leaves a field alone.
#[derive(Debug, Clone, Default)]
pub struct SecretPatch {
    /// New name.
    pub name: Option<String>,
    /// New environment variable name (command keys).
    pub env_name: Option<String>,
    /// New hint.
    pub hint: Option<String>,
    /// New list of Bots that may use it.
    pub bots: Option<Vec<i64>>,
    /// New value (write-only). For a login, card or contact it is the JSON
    /// text of the fields to change; the others stay as they are.
    pub value: Option<String>,
}

/// When, by whom and for what a secret was last used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastUse {
    /// Milliseconds since the Unix epoch.
    pub at_ms: i64,
    /// Bot name, or who else used it.
    pub by: String,
    /// What it was used for.
    pub purpose: String,
}

/// A secret without its value.
#[derive(Debug, Clone)]
pub struct SecretInfo {
    /// Row id.
    pub id: i64,
    /// Kind, as in [`Kind::as_str`].
    pub kind: String,
    /// Name.
    pub name: String,
    /// Environment variable of a command key.
    pub env_name: Option<String>,
    /// Hint for the Bot.
    pub hint: String,
    /// The fields a list may show: sites and user name of a login, brand,
    /// last four digits and expiry of a card. Never a value.
    pub meta: Value,
    /// Bots that may use it.
    pub bots: Vec<i64>,
    /// Creation time.
    pub created_ms: i64,
    /// Last change.
    pub updated_ms: i64,
    /// Last use, if any.
    pub last_used: Option<LastUse>,
    /// What holds this secret (service names, HTTPS, push). Not empty means
    /// it cannot be deleted here.
    pub used_by: Vec<String>,
}

/// One use of a secret by a Bot, for the activity log.
#[derive(Debug, Clone, Copy)]
pub struct Use<'a> {
    /// The Bot using it.
    pub bot_id: i64,
    /// What for, e.g. the command line with placeholders still in it.
    pub purpose: &'a str,
    /// Who approved it, e.g. `user` or `規則`.
    pub approved_by: &'a str,
}
