//! Conversations, memory, skills and vault items of an import.

use anybot_core::render;
use anybot_legacy::{Old, OldThread, OldVaultItem, Role};
use anybot_memory::notes::{NoteWrite, save};
use anybot_skills::pack::Incoming;
use anybot_store::{Kind, NewEvent, NewSecret};
use serde_json::{Value, json};

use super::make::Job;

/// The first line of the person's first message, as the title of a conversation without one.
fn first_line(t: &OldThread) -> String {
    t.messages
        .iter()
        .find(|m| m.role == Role::User)
        .and_then(|m| m.text.lines().map(str::trim).find(|l| !l.is_empty()))
        .map(|l| l.chars().take(40).collect())
        .unwrap_or_default()
}

/// The new fields of an old vault item, by kind (wiki 10 「kinds」).
fn secret_fields(item: &OldVaultItem) -> Option<(Kind, Value)> {
    let old: Value = serde_json::from_str(item.secret.expose()).unwrap_or(Value::Null);
    let s = |k: &str| {
        old.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let first = |k: &str| {
        old.get(k)
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    Some(match item.kind.as_str() {
        "login" => (
            Kind::Login,
            json!({ "sites": item.sites, "username": item.username, "password": s("password") }),
        ),
        "card" => {
            let month = old.get("exp_month").and_then(Value::as_u64).unwrap_or(0);
            let year = old.get("exp_year").and_then(Value::as_u64).unwrap_or(0) % 100;
            (
                Kind::Card,
                json!({ "number": s("number"), "expiry": format!("{month:02}/{year:02}"),
                        "cvv": s("csc"), "holder": s("holder"), "billing": s("billing") }),
            )
        }
        "contact" => (
            Kind::Contact,
            json!({ "name": s("name"), "address": s("address"), "phone": first("phones"), "email": first("emails") }),
        ),
        _ => return None,
    })
}

impl Job<'_> {
    pub(super) async fn threads(&mut self, old: &Old) -> Result<(), String> {
        self.step("threads");
        for b in &old.bots {
            let Some(&bot) = self.bots.get(&b.id) else {
                continue;
            };
            // the open conversation last, so it is the one the Bot opens on
            for t in b.threads.iter().rev() {
                self.thread(bot, t).await?;
                self.tick();
            }
        }
        Ok(())
    }

    async fn thread(&mut self, bot: i64, t: &OldThread) -> Result<(), String> {
        if self.found("thread", &t.key).await?.is_some() {
            self.report.again("threads");
            return Ok(());
        }
        let db = self.db().clone();
        let err = |e: anybot_store::Error| e.to_string();
        let thread = db
            .create_thread(bot)
            .await
            .map_err(err)?
            .ok_or("import_no_bot")?;
        self.record("thread", &t.key, thread.id).await?;
        if t.title.trim().is_empty() {
            db.set_auto_title(thread.id, &first_line(t))
                .await
                .map_err(err)?;
        } else {
            db.rename_thread(thread.id, t.title.trim())
                .await
                .map_err(err)?;
        }
        let events: Vec<NewEvent> = t
            .messages
            .iter()
            .map(|m| {
                let role = if m.role == Role::User { "user" } else { "bot" };
                let mut body = json!({ "role": role, "text": m.text, "at": m.at_ms });
                if !m.tools.is_empty() {
                    body["tools"] = json!(m.tools);
                }
                let mut e = NewEvent::new("chat.imported", "import", body.to_string());
                e.bot_id = Some(bot);
                e.thread_id = Some(thread.id);
                e
            })
            .collect();
        db.append_all(events).await.map_err(err)?;
        self.report.add("threads", 1);
        self.report.add("messages", t.messages.len());
        Ok(())
    }

    /// One note per Bot, and 「關於你」 as one note every Bot sees (wiki 22).
    pub(super) async fn memories(&mut self, old: &Old) -> Result<(), String> {
        self.step("memory");
        let mut owners: Vec<u64> = old.memories.iter().map(|m| m.bot).collect();
        owners.dedup();
        owners.sort_unstable();
        owners.dedup();
        for owner in owners {
            let key = format!("memory:{owner}");
            if self.found("note", &key).await?.is_some() {
                self.report.again("memories");
                continue;
            }
            let bot = self.bots.get(&owner).copied();
            if owner != 0 && bot.is_none() {
                continue;
            }
            let lines: Vec<String> = old
                .memories
                .iter()
                .filter(|m| m.bot == owner)
                .map(|m| format!("- {}", m.text.replace('\n', " ")))
                .collect();
            let title = if owner == 0 {
                "about_you_title"
            } else {
                "memory_title"
            };
            let note = save(
                self.db(),
                NoteWrite {
                    note_id: None,
                    title: Some(render(self.lang, &format!("import.{title}"), &[])),
                    kind: None,
                    scope: Some(if owner == 0 { "all" } else { "bot" }.into()),
                    owner_bot: bot,
                    pinned: None,
                    body: lines.join("\n"),
                    made_by: "user".into(),
                    author: "user".into(),
                    from: None,
                },
            )
            .await
            .map_err(|e| e.to_string())?;
            self.record("note", &key, note.id).await?;
            self.report.add("memories", lines.len());
        }
        if !old.memories.is_empty() {
            self.tick();
        }
        Ok(())
    }

    /// Each skill of the person's waits for a yes on its card (wiki 14).
    pub(super) async fn skills(&mut self, old: &Old) -> Result<(), String> {
        self.step("skills");
        let mut staged: Vec<(String, i64)> = Vec::new();
        for s in &old.skills {
            self.tick();
            if self.found("skill", &s.name).await?.is_some() {
                self.report.again("skills");
                continue;
            }
            let files = s
                .files
                .iter()
                .map(|(path, content)| Incoming {
                    path: path.clone(),
                    content: content.clone(),
                    symlink: false,
                })
                .collect();
            match anybot_skills::pending::stage(self.db(), "import", &self.source, None, files)
                .await
            {
                Ok(id) => {
                    self.record("skill", &s.name, id).await?;
                    staged.push((s.name.to_lowercase(), id));
                    self.report.skills_pending.push((id, s.name.clone()));
                    self.report.add("skills", 1);
                }
                Err(anybot_skills::Error::Bad(why)) => {
                    self.report.skills_refused.push((s.name.clone(), why));
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        self.tick_skills(old, &staged).await
    }

    /// Give each imported Bot the skills it had ticked (matched by name): the ones already in
    /// the library now, the waiting ones when the person installs them (wiki 22).
    async fn tick_skills(&self, old: &Old, staged: &[(String, i64)]) -> Result<(), String> {
        let db = self.db();
        let err = |e: anybot_store::Error| e.to_string();
        for b in &old.bots {
            let (Some(&bot), Some(names)) = (self.bots.get(&b.id), b.skills.as_ref()) else {
                continue;
            };
            for name in names {
                if let Some(skill) = db.skill_by_name(name).await.map_err(err)? {
                    db.skill_tick_for_bots(&[bot], skill.id)
                        .await
                        .map_err(err)?;
                } else if let Some((_, id)) = staged.iter().find(|(n, _)| *n == name.to_lowercase())
                {
                    db.pending_add_bots(*id, vec![bot]).await.map_err(err)?;
                }
            }
        }
        Ok(())
    }

    pub(super) async fn vault(&mut self, old: &Old) -> Result<(), String> {
        self.step("secrets");
        for (i, item) in old.vault.iter().enumerate() {
            self.tick();
            let key = format!("vault:{i}:{}", item.title);
            if self.found("secret", &key).await?.is_some() {
                self.report.again("secrets");
                continue;
            }
            let Some((kind, fields)) = secret_fields(item) else {
                continue;
            };
            let name = if item.title.trim().is_empty() {
                kind.as_str().to_owned()
            } else {
                item.title.clone()
            };
            let new = NewSecret {
                kind,
                name: name.clone(),
                env_name: None,
                hint: String::new(),
                bots: Vec::new(),
                value: fields.to_string(),
            };
            match self.state.vault().add_secret(self.db(), new).await {
                Ok(id) => {
                    self.record("secret", &key, id).await?;
                    self.report.add("secrets", 1);
                }
                Err(e) => self
                    .report
                    .secrets_refused
                    .push((name, crate::error::ApiError::from(e).code().to_owned())),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use anybot_legacy::{OldMessage, Secret};

    use super::*;

    #[test]
    fn a_thread_without_a_title_takes_the_first_words() {
        let m = |role, text: &str| OldMessage {
            role,
            text: text.into(),
            at_ms: 0,
            tools: Vec::new(),
        };
        let t = OldThread {
            key: "k".into(),
            title: String::new(),
            messages: vec![m(Role::Bot, "hi"), m(Role::User, "\n  plan a trip\nmore")],
        };
        assert_eq!(first_line(&t), "plan a trip");
    }

    #[test]
    fn vault_items_become_the_new_fields() {
        let item = |kind: &str, secret: Value| OldVaultItem {
            kind: kind.into(),
            title: "t".into(),
            sites: vec!["a.b".into()],
            username: "u".into(),
            secret: Secret::new(secret.to_string()),
        };
        let (k, f) = secret_fields(&item("login", json!({ "password": "pw" }))).unwrap();
        assert_eq!(
            (k, f["password"].as_str(), f["username"].as_str()),
            (Kind::Login, Some("pw"), Some("u"))
        );
        let (_, f) = secret_fields(&item(
            "card",
            json!({ "number": "4111", "exp_month": 3, "exp_year": 2029, "csc": "123" }),
        ))
        .unwrap();
        assert_eq!(
            (f["expiry"].as_str(), f["cvv"].as_str()),
            (Some("03/29"), Some("123"))
        );
        let (_, f) = secret_fields(&item(
            "contact",
            json!({ "name": "D", "phones": ["0912"], "emails": [] }),
        ))
        .unwrap();
        assert_eq!(
            (f["phone"].as_str(), f["email"].as_str()),
            (Some("0912"), Some(""))
        );
        assert!(secret_fields(&item("other", json!({}))).is_none());
    }
}
