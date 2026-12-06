//! What was read from an old folder: plain data in the new version's terms, nothing written yet.

use std::path::PathBuf;

use serde::Serialize;
use serde_json::Value;
use zeroize::Zeroizing;

/// An opened key, password or token. Never printed (NFR-mig-2) and wiped when dropped.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Secret(Zeroizing<String>);

impl Secret {
    /// Wrap a plaintext.
    pub fn new(text: String) -> Self {
        Self(Zeroizing::new(text))
    }

    /// The plaintext; only for sealing it again with the new master key.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Nothing in it.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(***)")
    }
}

/// A model service of the old version (`state.json` → `providers`).
#[derive(Debug, Clone, PartialEq)]
pub struct OldProvider {
    /// The old key: `xai`, `openai`, `custom`…
    pub key: String,
    /// Address; empty means the service's usual one.
    pub base_url: String,
    /// Default model; may be empty.
    pub default_model: String,
    /// The opened key, if there was one and it could be opened.
    pub api_key: Option<Secret>,
    /// There was a sealed key that could not be opened: it has to be typed again.
    pub key_locked: bool,
}

/// Who wrote a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// The person.
    User,
    /// The Bot.
    Bot,
}

/// One message worth keeping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OldMessage {
    /// Who.
    pub role: Role,
    /// The words.
    pub text: String,
    /// When (ms; the old messages are already in ms).
    pub at_ms: i64,
    /// The tools a Bot reply used, one short line each (`browser: open https://…`).
    pub tools: Vec<String>,
}

/// One conversation of a Bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OldThread {
    /// Stable within the folder: what the mapping table remembers.
    pub key: String,
    /// Title; empty lets the new version name it.
    pub title: String,
    /// The messages, oldest first.
    pub messages: Vec<OldMessage>,
}

/// One Bot.
#[derive(Debug, Clone, PartialEq)]
pub struct OldBot {
    /// Old id (only meaningful in that folder).
    pub id: u64,
    /// Name.
    pub name: String,
    /// One-line description.
    pub description: String,
    /// soul, instructions, strengths and not-for, folded into one text by the caller.
    pub instructions: String,
    /// Strengths (擅長), kept apart so the caller labels it in its language.
    pub strengths: String,
    /// What not to ask it (不找它做的事).
    pub not_for: String,
    /// Old avatar shape and colour.
    pub shape: String,
    /// Old avatar colour.
    pub color: String,
    /// Main model: (provider key, model).
    pub model: (String, String),
    /// Fallbacks, at most three.
    pub fallbacks: Vec<(String, String)>,
    /// `auto`, `fast`, `balanced` or `deep`.
    pub thinking: String,
    /// Files and commands were on.
    pub tools_files: bool,
    /// The browser was among its abilities (None in the old file means all).
    pub tools_browser: bool,
    /// Ticked skills by name; `None` means every skill.
    pub skills: Option<Vec<String>>,
    /// Its own permission rules (only reported, never carried over).
    pub allow_rules: Vec<String>,
    /// It was a group (members are not carried over).
    pub group: bool,
    /// Its conversations.
    pub threads: Vec<OldThread>,
}

/// One memory; `bot` 0 is 「關於你」.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OldMemory {
    /// Old Bot id, 0 for everyone.
    pub bot: u64,
    /// What was remembered.
    pub text: String,
}

/// One skill the person made or brought in (built-in ones are left to the new version).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OldSkill {
    /// Name.
    pub name: String,
    /// Its files, `SKILL.md` first.
    pub files: Vec<(String, Vec<u8>)>,
}

/// A saved login, card or contact of the old vault.
#[derive(Debug, Clone, PartialEq)]
pub struct OldVaultItem {
    /// `login`, `card` or `contact`.
    pub kind: String,
    /// Title.
    pub title: String,
    /// Sites (logins).
    pub sites: Vec<String>,
    /// User name (logins).
    pub username: String,
    /// Everything secret, as one JSON text.
    pub secret: Secret,
}

/// One page of the old version, to become a Markdown file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OldPage {
    /// Old id.
    pub id: u64,
    /// Author Bot (old id); may name a Bot that is gone.
    pub bot: u64,
    /// Title.
    pub title: String,
    /// Body (Markdown).
    pub body: String,
    /// Created (ms).
    pub created_ms: i64,
    /// Changed (ms).
    pub updated_ms: i64,
    /// Earlier versions: (revision, at ms, body).
    pub history: Vec<(u32, i64, String)>,
}

/// One MCP connector, kept to be restored later.
#[derive(Debug, Clone, PartialEq)]
pub struct OldMcp {
    /// Name.
    pub name: String,
    /// Its settings with every secret value taken out.
    pub config: Value,
    /// The secret values: (field path like `env.API_KEY`, value).
    pub secrets: Vec<(String, Secret)>,
}

/// Something of the old version that is exported as JSON (routines, workflows…).
#[derive(Debug, Clone, PartialEq)]
pub struct OldOther {
    /// `routines`, `workflows`, `goals`, `plans` or `channels`.
    pub kind: String,
    /// How many.
    pub count: usize,
    /// The data (secrets taken out).
    pub data: Value,
}

/// Something in the folder that is not carried over, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skipped {
    /// File or folder name.
    pub name: String,
    /// Size in bytes.
    pub bytes: u64,
    /// Code of the reason (`cache`, `browser_keys`, `temporary`, `copy_of_brain`, `later`, `account`).
    pub why: String,
}

/// Everything read from one old folder.
#[derive(Debug, Clone, Default)]
pub struct Old {
    /// The folder, as given.
    pub folder: PathBuf,
    /// This is a screen end (畫面端): the brain's id, whose data is elsewhere.
    pub screen_end: Option<String>,
    /// The old key was found.
    pub key_found: bool,
    /// Model services.
    pub providers: Vec<OldProvider>,
    /// Bots.
    pub bots: Vec<OldBot>,
    /// Memories.
    pub memories: Vec<OldMemory>,
    /// Skills of the person's.
    pub skills: Vec<OldSkill>,
    /// Vault items.
    pub vault: Vec<OldVaultItem>,
    /// A vault was there but could not be opened.
    pub vault_locked: bool,
    /// Pages.
    pub pages: Vec<OldPage>,
    /// MCP connectors.
    pub mcp: Vec<OldMcp>,
    /// Exported as JSON.
    pub other: Vec<OldOther>,
    /// Old permission switches that were on (`direct_mode`, `smart_mode`, `always_approve`, `auto_review`).
    pub permission_switches: Vec<String>,
    /// The ChatGPT sign-in was set up (not carried over).
    pub chatgpt: bool,
    /// Not carried over.
    pub skipped: Vec<Skipped>,
}

#[cfg(test)]
mod tests {
    use super::*;

    // NFR-mig-2: a secret prints as stars
    #[test]
    fn a_secret_never_prints() {
        let s = Secret::new("sk-123".into());
        assert_eq!(format!("{s:?}"), "Secret(***)");
        assert_eq!(s.expose(), "sk-123");
        assert!(!s.is_empty() && Secret::default().is_empty());
    }
}
