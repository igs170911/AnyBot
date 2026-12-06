//! The preview (FR-mig-4): how many of each, what stays behind and why, what needs a look; never a secret value (NFR-mig-2).

use serde::Serialize;

use crate::model::{Old, Skipped};

/// One kind exported as JSON and how many there are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Count {
    /// `routines`, `workflows`, `goals`, `plans` or `channels`.
    pub kind: String,
    /// How many.
    pub count: usize,
}

/// What an import of the folder would bring. Counts only, nothing secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Preview {
    /// The folder.
    pub folder: String,
    /// The brain's id when this folder is a screen end.
    pub screen_end: Option<String>,
    /// The old key was found.
    pub key_found: bool,
    /// Bots.
    pub bots: usize,
    /// Bots that were groups (members are not carried over).
    pub groups: usize,
    /// Model services.
    pub providers: usize,
    /// Keys that open and come along.
    pub keys: usize,
    /// Services whose key could not be opened: to be typed again.
    pub keys_locked: Vec<String>,
    /// Conversations.
    pub threads: usize,
    /// Messages.
    pub messages: usize,
    /// Memories.
    pub memories: usize,
    /// Skills of the person's (each asks first).
    pub skills: usize,
    /// Vault items.
    pub vault: usize,
    /// A vault that could not be opened.
    pub vault_locked: bool,
    /// Pages.
    pub pages: usize,
    /// Pages whose author Bot is gone.
    pub orphan_pages: usize,
    /// MCP connectors.
    pub mcp: usize,
    /// Kinds exported as JSON.
    pub other: Vec<Count>,
    /// Old permission rules that are not carried over.
    pub rules: usize,
    /// Old permission switches that were on.
    pub permission_switches: Vec<String>,
    /// The ChatGPT sign-in was set up (not carried over).
    pub chatgpt: bool,
    /// Left behind.
    pub skipped: Vec<Skipped>,
}

impl Old {
    /// The preview of what was read.
    pub fn preview(&self) -> Preview {
        let threads = self.bots.iter().flat_map(|b| &b.threads);
        Preview {
            folder: self.folder.display().to_string(),
            screen_end: self.screen_end.clone(),
            key_found: self.key_found,
            bots: self.bots.len(),
            groups: self.bots.iter().filter(|b| b.group).count(),
            providers: self.providers.len(),
            keys: self
                .providers
                .iter()
                .filter(|p| p.api_key.is_some())
                .count(),
            keys_locked: self
                .providers
                .iter()
                .filter(|p| p.key_locked)
                .map(|p| p.key.clone())
                .collect(),
            threads: threads.clone().count(),
            messages: threads.map(|t| t.messages.len()).sum(),
            memories: self.memories.len(),
            skills: self.skills.len(),
            vault: self.vault.len(),
            vault_locked: self.vault_locked,
            pages: self.pages.len(),
            orphan_pages: self
                .pages
                .iter()
                .filter(|p| !self.bots.iter().any(|b| b.id == p.bot))
                .count(),
            mcp: self.mcp.len(),
            other: self
                .other
                .iter()
                .map(|o| Count {
                    kind: o.kind.clone(),
                    count: o.count,
                })
                .collect(),
            rules: self.bots.iter().map(|b| b.allow_rules.len()).sum(),
            permission_switches: self.permission_switches.clone(),
            chatgpt: self.chatgpt,
            skipped: self.skipped.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{OldBot, OldPage, OldProvider};

    #[test]
    fn orphan_pages_and_locked_keys_are_counted() {
        let old = Old {
            bots: vec![OldBot {
                id: 1,
                name: "a".into(),
                description: String::new(),
                instructions: String::new(),
                strengths: String::new(),
                not_for: String::new(),
                shape: String::new(),
                color: String::new(),
                model: (String::new(), String::new()),
                fallbacks: Vec::new(),
                thinking: "auto".into(),
                tools_files: false,
                tools_browser: true,
                skills: None,
                allow_rules: vec!["x".into()],
                group: true,
                threads: Vec::new(),
            }],
            providers: vec![OldProvider {
                key: "xai".into(),
                base_url: String::new(),
                default_model: String::new(),
                api_key: None,
                key_locked: true,
            }],
            pages: vec![
                OldPage {
                    id: 1,
                    bot: 1,
                    title: String::new(),
                    body: String::new(),
                    created_ms: 0,
                    updated_ms: 0,
                    history: Vec::new(),
                },
                OldPage {
                    id: 2,
                    bot: 9,
                    title: String::new(),
                    body: String::new(),
                    created_ms: 0,
                    updated_ms: 0,
                    history: Vec::new(),
                },
            ],
            ..Old::default()
        };
        let p = old.preview();
        assert_eq!((p.orphan_pages, p.groups, p.rules, p.keys), (1, 1, 1, 0));
        assert_eq!(p.keys_locked, ["xai"]);
    }
}
