//! The parts of the old `state.json` and chat files the importer reads; every field optional, unknown ones ignored.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

/// `state.json`.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct State {
    pub bots: Vec<Bot>,
    pub providers: BTreeMap<String, ProviderSettings>,
    pub skills: Vec<Skill>,
    pub about_you: Vec<String>,
    pub pages: Vec<Page>,
    pub workflows: Vec<Value>,
    pub channels: Vec<Value>,
    pub mcp_servers: Vec<Value>,
    pub direct_mode: bool,
    pub smart_mode: bool,
    pub always_approve: bool,
    pub auto_review: bool,
    pub remote: Remote,
}

/// `state.json` → `remote`: only what tells a screen end.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Remote {
    pub brain_id: String,
}

/// `state.json` → `providers.<key>`.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ProviderSettings {
    pub api_key: String,
    pub base_url: String,
    pub default_model: String,
}

/// A model of a Bot or a fallback (`provider` is the enum name, e.g. `Xai`).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Fallback {
    pub provider: String,
    pub model: String,
}

/// `state.json` → `bots[]`.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Bot {
    pub id: u64,
    pub name: String,
    pub description: String,
    pub instructions: String,
    pub soul: String,
    pub strengths: String,
    pub not_for: String,
    pub shape: String,
    pub color: String,
    pub provider: String,
    pub model: String,
    pub fallbacks: Vec<Fallback>,
    pub thinking: String,
    pub tools_enabled: bool,
    pub allow_rules: Vec<String>,
    pub members: Vec<u64>,
    pub memories: Vec<String>,
    pub skills: Option<Vec<String>>,
    pub abilities: Option<Vec<String>>,
    pub routines: Vec<Value>,
    pub goal: Option<Value>,
    pub plan: Option<Value>,
    /// Chats still inside `state.json` (an older save): newer than the chat files.
    pub messages: Vec<Message>,
    pub threads: Vec<Thread>,
    pub chat_title: String,
}

/// A tool call of a reply.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ToolCall {
    pub name: String,
    pub args: String,
}

/// A message: `role` is `User`, `Assistant` or `Tool`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Message {
    pub role: String,
    pub text: String,
    pub tool_calls: Vec<ToolCall>,
    pub summary: bool,
    pub note: bool,
    pub interrupted: bool,
    pub at: i64,
}

/// What a thread's archive says (third item of a thread).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ThreadArchive {
    pub archived: usize,
    pub folder: String,
}

/// One earlier conversation: `[title, messages]` or `[title, messages, archive]`.
#[derive(Debug, Default)]
pub struct Thread(pub String, pub Vec<Message>, pub ThreadArchive);

impl<'de> Deserialize<'de> for Thread {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let parts: Vec<Value> = Vec::deserialize(d)?;
        let mut it = parts.into_iter();
        let title = it
            .next()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        let msgs = it
            .next()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        let arch = it
            .next()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        Ok(Self(title, msgs, arch))
    }
}

/// `chats/bot-<id>.json`.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChatFile {
    pub messages: Vec<Message>,
    pub threads: Vec<Thread>,
    pub archived: Option<usize>,
}

/// `state.json` → `skills[]`.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub instructions: String,
    pub source: String,
}

/// An earlier version of a page.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct PageVersion {
    pub revision: u32,
    pub at: i64,
    pub body: String,
}

/// `state.json` → `pages[]`.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Page {
    pub id: u64,
    pub bot: u64,
    pub title: String,
    pub body: String,
    pub created: i64,
    pub updated: i64,
    pub history: Vec<PageVersion>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thread_reads_with_or_without_its_archive() {
        let two: Thread =
            serde_json::from_str(r#"["t", [{"role":"User","text":"hi","at":5}]]"#).unwrap();
        assert_eq!((two.0.as_str(), two.1.len(), two.2.archived), ("t", 1, 0));
        let three: Thread =
            serde_json::from_str(r#"["u", [], {"archived": 3, "mark": 1, "folder": "f"}]"#)
                .unwrap();
        assert_eq!((three.2.archived, three.2.folder.as_str()), (3, "f"));
    }

    #[test]
    fn unknown_fields_and_missing_ones_are_fine() {
        let s: State =
            serde_json::from_str(r#"{"bots":[{"id":2,"name":"B","zzz":1}],"theme":"Dark"}"#)
                .unwrap();
        assert_eq!(s.bots[0].id, 2);
        assert!(s.bots[0].skills.is_none());
    }
}
