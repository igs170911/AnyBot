//! The import job: model services with their keys sealed again, and Bots through the same pack path as a Bot file (always 「照規則」).

use std::collections::HashMap;

use anybot_core::{Face, Lang, render};
use anybot_legacy::{Old, OldBot, OldProvider};
use anybot_store::{Db, NewProvider, PackUse};
use serde_json::{Value, json};

use super::Report;
use crate::state::AppState;

/// One running import.
pub(crate) struct Job<'a> {
    pub state: &'a AppState,
    pub batch: i64,
    pub source: String,
    pub lang: Lang,
    pub report: Report,
    /// Old service key → new service id.
    pub services: HashMap<String, i64>,
    /// Old Bot id → new Bot id.
    pub bots: HashMap<u64, i64>,
    /// Old service key → its default model (for a Bot that named none).
    defaults: HashMap<String, String>,
}

/// The new service an old one becomes: name, protocol, address (empty: agent `claude`).
fn service_for(p: &OldProvider) -> Option<(&'static str, &'static str, String)> {
    let base = |default: &str| {
        let b = p.base_url.trim().trim_end_matches('/');
        if b.is_empty() {
            default.to_owned()
        } else {
            b.to_owned()
        }
    };
    Some(match p.key.as_str() {
        "xai" => ("xAI", "openai", base("https://api.x.ai/v1")),
        "openai" => ("OpenAI", "openai", base("https://api.openai.com/v1")),
        "anthropic" => {
            let b = base("https://api.anthropic.com");
            ("Claude", "anthropic", b.trim_end_matches("/v1").to_owned())
        }
        "gemini" => (
            "Gemini",
            "openai",
            base("https://generativelanguage.googleapis.com/v1beta/openai"),
        ),
        "openrouter" => ("OpenRouter", "openai", base("https://openrouter.ai/api/v1")),
        "opencode-go" => {
            let b = base("https://opencode.ai/inference/go");
            let b = if b.ends_with("/v1") {
                b
            } else {
                format!("{b}/openai/v1")
            };
            ("OpenCode Go", "openai", b)
        }
        "ollama" => ("Ollama", "openai", base("http://localhost:11434/v1")),
        "custom" => ("Custom", "openai", base("http://localhost:8080/v1")),
        "claude-code" => ("Claude Code", "acp", String::new()),
        _ => return None,
    })
}

/// How many of each an earlier import of `source` already brought (for the preview).
pub(crate) async fn already(db: &Db, source: &str, old: &Old) -> Value {
    let mut n = HashMap::<&str, usize>::new();
    let mut probe = async |kind: &'static str, key: String| {
        if db
            .import_found(source, kind, &key)
            .await
            .ok()
            .flatten()
            .is_some()
        {
            *n.entry(kind).or_default() += 1;
        }
    };
    for p in &old.providers {
        probe("provider", p.key.clone()).await;
    }
    for b in &old.bots {
        probe("bot", b.id.to_string()).await;
        for t in &b.threads {
            probe("thread", t.key.clone()).await;
        }
    }
    for s in &old.skills {
        probe("skill", s.name.clone()).await;
    }
    for p in &old.pages {
        probe("page", p.id.to_string()).await;
    }
    json!(n)
}

impl<'a> Job<'a> {
    pub fn new(state: &'a AppState, batch: i64, source: &str, lang: Lang) -> Self {
        Self {
            state,
            batch,
            source: source.to_owned(),
            lang,
            report: Report::default(),
            services: HashMap::new(),
            bots: HashMap::new(),
            defaults: HashMap::new(),
        }
    }

    pub fn db(&self) -> &Db {
        self.state.db()
    }

    /// What an earlier import of the same folder made of `kind`/`key`.
    pub async fn found(&self, kind: &str, key: &str) -> Result<Option<String>, String> {
        self.db()
            .import_found(&self.source, kind, key)
            .await
            .map_err(|e| e.to_string())
    }

    /// Remember what `kind`/`key` became, and move the progress line on.
    pub async fn record(&self, kind: &str, key: &str, id: impl ToString) -> Result<(), String> {
        let id = id.to_string();
        self.db()
            .import_record(self.batch, kind, key, &id)
            .await
            .map_err(|e| e.to_string())
    }

    pub fn step(&self, name: &str) {
        self.state.imports().set(|p| p.step = name.into());
    }

    pub fn tick(&self) {
        self.state.imports().set(|p| p.done += 1);
    }

    /// Everything, in order; the first error stops it (the caller takes the batch back).
    pub async fn all(&mut self, old: &Old) -> Result<(), String> {
        self.report = Report::from_old(old);
        self.step("providers");
        for p in &old.providers {
            self.provider(p).await?;
            self.tick();
        }
        self.step("bots");
        for b in &old.bots {
            self.bot(b).await?;
            self.tick();
        }
        self.threads(old).await?;
        self.memories(old).await?;
        self.skills(old).await?;
        self.vault(old).await?;
        self.outputs(old).await
    }

    async fn provider(&mut self, p: &OldProvider) -> Result<(), String> {
        self.defaults.insert(p.key.clone(), p.default_model.clone());
        if let Some(id) = self.found("provider", &p.key).await? {
            self.services.insert(p.key.clone(), id.parse().unwrap_or(0));
            self.report.again("providers");
            return Ok(());
        }
        let Some((name, protocol, base)) = service_for(p) else {
            self.report.unknown_services.push(p.key.clone());
            return Ok(());
        };
        let db = self.db().clone();
        let agent = protocol == "acp";
        let here = db.list_providers().await.map_err(|e| e.to_string())?;
        if let Some(same) = here.iter().find(|x| {
            x.protocol == protocol
                && if agent {
                    x.agent_kind.as_deref() == Some("claude")
                } else {
                    x.base_url.trim_end_matches('/') == base
                }
        }) {
            self.services.insert(p.key.clone(), same.id);
            if !self.report.reused.contains(&same.name) {
                self.report.reused.push(same.name.clone());
            }
            return Ok(());
        }
        let mut new = NewProvider::api(name, protocol, base);
        if agent {
            new.mode = "agent".into();
            new.agent_kind = Some("claude".into());
        }
        let made = db.add_provider(new).await.map_err(|e| e.to_string())?;
        self.record("provider", &p.key, made.id).await?;
        self.services.insert(p.key.clone(), made.id);
        self.report.add("providers", 1);
        if let Some(key) = &p.api_key {
            self.state
                .vault()
                .set_provider_key(&db, made.id, name, key.expose())
                .await
                .map_err(|e| e.to_string())?;
            self.report.add("keys", 1);
        }
        Ok(())
    }

    /// The pack a Bot file would hold, made from an old Bot.
    fn pack_of(&self, b: &OldBot, models: &[(String, String)]) -> Value {
        let t = |k: &str| render(self.lang, &format!("import.{k}"), &[]);
        let mut instructions = b.instructions.clone();
        for (label, text) in [("strengths", &b.strengths), ("not_for", &b.not_for)] {
            if !text.is_empty() {
                instructions.push_str(&format!("\n\n{}{text}", t(label)));
            }
        }
        let instructions: String = instructions
            .trim()
            .chars()
            .take(anybot_core::INSTRUCTIONS_MAX)
            .collect();
        let name: String = b.name.chars().take(anybot_core::NAME_MAX).collect();
        let name = if name.trim().is_empty() {
            "Bot".to_owned()
        } else {
            name
        };
        let face = Face::from_json(&json!({ "shape": b.shape, "color": b.color.to_lowercase() }))
            .unwrap_or_else(|_| anybot_core::face_from_name(&name));
        let thinking = b.thinking.clone();
        let models: Vec<Value> = models
            .iter()
            .enumerate()
            .filter_map(|(rank, (key, model))| {
                let id = *self.services.get(key)?;
                anybot_core::check_model_entry(model, &thinking).ok()?;
                Some(json!({ "rank": rank, "model": model, "thinking": thinking, "provider_id": id }))
            })
            .collect();
        let mut settings = json!({
            "bot.tools.files": b.tools_files,
            "bot.tools.browser": b.tools_browser,
        });
        if b.skills.is_some() {
            // ticked ones only; the ticks themselves are made once the skills exist
            settings["bot.skills.mode"] = json!("selected");
        }
        json!({
            "anybot": 1,
            "bot": {
                "name": name,
                "description": b.description.chars().take(anybot_core::DESCRIPTION_MAX).collect::<String>(),
                "instructions": instructions,
                "face": face.to_json(),
            },
            "settings": settings,
            "models": models,
        })
    }

    async fn bot(&mut self, b: &OldBot) -> Result<(), String> {
        if let Some(id) = self.found("bot", &b.id.to_string()).await? {
            self.bots.insert(b.id, id.parse().unwrap_or(0));
            self.report.again("bots");
            return Ok(());
        }
        let mut models = vec![b.model.clone()];
        models.extend(b.fallbacks.iter().cloned());
        let models = self.with_defaults(models);
        let pack = self.pack_of(b, &models);
        let how = PackUse {
            foreign: true,
            numbered: render(self.lang, "import.numbered", &[]),
            ..PackUse::default()
        };
        let made = self
            .db()
            .import_bot(&pack, how)
            .await
            .map_err(|e| e.to_string())?;
        self.record("bot", &b.id.to_string(), made.id).await?;
        self.bots.insert(b.id, made.id);
        self.report.add("bots", 1);
        Ok(())
    }

    /// A model left empty is the service's default one; a model still empty is dropped.
    fn with_defaults(&self, models: Vec<(String, String)>) -> Vec<(String, String)> {
        models
            .into_iter()
            .filter(|(key, _)| self.services.contains_key(key))
            .map(|(key, m)| {
                let m = if m.trim().is_empty() {
                    self.defaults.get(&key).cloned().unwrap_or_default()
                } else {
                    m
                };
                (key, m)
            })
            .filter(|(_, m)| !m.trim().is_empty())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(key: &str, base: &str) -> OldProvider {
        OldProvider {
            key: key.into(),
            base_url: base.into(),
            default_model: String::new(),
            api_key: None,
            key_locked: false,
        }
    }

    #[test]
    fn old_services_map_to_the_new_templates() {
        assert_eq!(
            service_for(&p("xai", "")).unwrap(),
            ("xAI", "openai", "https://api.x.ai/v1".into())
        );
        assert_eq!(
            service_for(&p("anthropic", "https://api.anthropic.com/v1/"))
                .unwrap()
                .2,
            "https://api.anthropic.com"
        );
        assert_eq!(
            service_for(&p("opencode-go", "")).unwrap().2,
            "https://opencode.ai/inference/go/openai/v1"
        );
        assert_eq!(
            service_for(&p("custom", "http://h:1/v1")).unwrap().2,
            "http://h:1/v1"
        );
        assert_eq!(service_for(&p("claude-code", "")).unwrap().1, "acp");
        for (key, name, base) in [
            ("openai", "OpenAI", "https://api.openai.com/v1"),
            (
                "gemini",
                "Gemini",
                "https://generativelanguage.googleapis.com/v1beta/openai",
            ),
            ("openrouter", "OpenRouter", "https://openrouter.ai/api/v1"),
            ("ollama", "Ollama", "http://localhost:11434/v1"),
        ] {
            let (n, proto, b) = service_for(&p(key, "  ")).unwrap();
            assert_eq!((n, proto, b.as_str()), (name, "openai", base));
        }
        // an address that already ends in /v1 is not given a second one
        assert_eq!(
            service_for(&p("opencode-go", "http://h/v1")).unwrap().2,
            "http://h/v1"
        );
        assert!(service_for(&p("chatgpt", "")).is_none());
    }
}
