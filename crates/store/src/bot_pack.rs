//! Export, import and copy of a Bot as one JSON pack (the `.anybot` file).

#[cfg(test)]
mod tests;

use anybot_core::{Face, Scope, SettingError};
use serde_json::{Map, Value, json};

use crate::error::{Error, Result};
use crate::settings::{Target, read_row};
use crate::{Bot, BotModel, Db, GateRule, Hook, NewBot, NewGateRule};

/// The version written to and accepted from a pack.
const VERSION: i64 = 1;

/// How a pack becomes a new Bot.
#[derive(Debug, Clone, Default)]
pub struct PackUse {
    /// From a file: the permission mode is forced to "rules" until you have
    /// looked, and the rule about this computer's data folder names this one's.
    pub foreign: bool,
    /// Copy: added after the name of the original.
    pub suffix: String,
    /// Copy: the Bot sits in the same rail section.
    pub group_id: Option<i64>,
    /// How a taken name is told apart, `{n}` being the number (FR-bot-6);
    /// empty means ` {n}`.
    pub numbered: String,
}

/// A setting that names machines by number: it means something only on this host, so a file leaves it out.
fn names_machines(key: &str) -> bool {
    matches!(key, "bot.machines" | "bot.machine_default")
}

/// A setting cut from the list (wiki 103): an older Bot file may still have it.
fn cut(key: &str) -> bool {
    anybot_core::CUT_SETTINGS.contains(&key)
}

fn bad(code: &'static str) -> Error {
    Error::BadPack(code)
}

fn rule_view(r: &GateRule) -> Value {
    json!({
        "category": r.category, "action": r.action, "target": r.target,
        "machine": r.machine, "result": r.result, "note": r.note, "enabled": r.enabled,
        "phase": r.hook.phase, "how": r.hook.how, "replace": r.hook.replace,
        "status": r.hook.status, "cases": r.hook.cases,
    })
}

fn text(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// A rule's machine that this computer does not know is the computer itself.
fn local_machine(machine: &str) -> String {
    if machine == "*" || machine == "host" {
        machine.to_owned()
    } else {
        "host".to_owned()
    }
}

fn rule_from(v: &Value, data_dir: Option<&str>) -> Result<NewGateRule> {
    let note = text(v, "note");
    let mut target = text(v, "target");
    if let (Some(dir), "@datadir") = (data_dir, note.as_str()) {
        target = format!("{dir}/**");
    }
    let rule = NewGateRule {
        category: text(v, "category"),
        action: text(v, "action"),
        target,
        machine: local_machine(&text(v, "machine")),
        result: text(v, "result"),
        note,
        enabled: v.get("enabled").and_then(Value::as_bool).unwrap_or(true),
        hook: Hook {
            phase: v
                .get("phase")
                .and_then(Value::as_str)
                .unwrap_or("before")
                .to_owned(),
            how: text(v, "how"),
            replace: text(v, "replace"),
            status: v
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("active")
                .to_owned(),
            cases: v
                .get("cases")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
            ..Hook::default()
        },
    };
    if !rule.hook.is_text() && rule.category != "text" {
        anybot_core::check_rule(
            &rule.category,
            &rule.action,
            &rule.target,
            &rule.machine,
            &rule.result,
        )
        .map_err(|code| Error::BadRule(code.to_owned()))?;
    }
    Ok(rule)
}

impl Db {
    /// Everything of a Bot that is not a conversation, a memory or a secret.
    /// `for_file` leaves out the ids that mean something only here.
    pub async fn export_bot(&self, id: i64, for_file: bool) -> Result<Value> {
        let bot = self.get_bot(id).await?.filter(|b| b.kind == "bot");
        let bot = bot.ok_or(Error::NoSuchBot(id))?;
        let settings = self
            .read(move |conn| {
                let mut out = Map::new();
                for def in anybot_core::SETTINGS
                    .iter()
                    .filter(|d| d.scope == Scope::Bot)
                    .filter(|d| !(for_file && names_machines(d.key)))
                {
                    if let Some(v) = read_row(conn, def.key, &Target::Bot(id))? {
                        out.insert(def.key.to_owned(), v);
                    }
                }
                Ok(out)
            })
            .await?;
        let mut models = Vec::new();
        for m in self.get_bot_models(id).await? {
            let Some(p) = self.get_provider(m.provider_id).await? else {
                continue;
            };
            let mut v = json!({
                "rank": m.rank, "model": m.model, "thinking": m.thinking,
                "provider": { "name": p.name, "protocol": p.protocol },
            });
            if !for_file {
                v["provider_id"] = json!(m.provider_id);
            }
            models.push(v);
        }
        let rules: Vec<Value> = self
            .gate_all_rules(id)
            .await?
            .iter()
            .map(rule_view)
            .collect();
        Ok(json!({
            "anybot": VERSION,
            "bot": {
                "name": bot.name, "description": bot.description,
                "instructions": bot.instructions, "face": bot.face.to_json(),
            },
            "settings": settings,
            "models": models,
            "rules": rules,
        }))
    }

    /// A name no live Bot has: `name`, then `name` with `numbered` filled in
    /// with 2, 3…
    async fn free_name(&self, name: &str, numbered: &str) -> Result<String> {
        let taken: Vec<String> = self
            .list_bots(false)
            .await?
            .into_iter()
            .map(|b| b.name.to_lowercase())
            .collect();
        let mut candidate = name.to_owned();
        let mut n = 1;
        while taken.contains(&candidate.to_lowercase()) {
            n += 1;
            let tail = if numbered.is_empty() {
                format!(" {n}")
            } else {
                numbered.replace("{n}", &n.to_string())
            };
            let keep = anybot_core::NAME_MAX - tail.chars().count();
            candidate = format!("{}{tail}", name.chars().take(keep).collect::<String>());
        }
        Ok(candidate)
    }

    /// Check a whole pack before anything is written: nothing out of range gets in.
    fn check_pack(&self, pack: &Value) -> Result<()> {
        if pack.get("anybot").and_then(Value::as_i64) != Some(VERSION) {
            return Err(bad("pack_version"));
        }
        let b = pack.get("bot").ok_or_else(|| bad("pack_broken"))?;
        anybot_core::check_bot_text(
            &text(b, "name"),
            &text(b, "description"),
            &text(b, "instructions"),
        )
        .map_err(Error::BadBotText)?;
        Face::from_json(b.get("face").unwrap_or(&Value::Null)).map_err(|_| bad("pack_broken"))?;
        let settings = pack.get("settings").and_then(Value::as_object);
        for (k, v) in settings.into_iter().flatten().filter(|(k, _)| !cut(k)) {
            let def = anybot_core::find(k).filter(|d| d.scope == Scope::Bot);
            let def = def.ok_or_else(|| SettingError::UnknownKey(k.clone()))?;
            def.check(v)?;
        }
        let models = pack.get("models").and_then(Value::as_array);
        for m in models.into_iter().flatten() {
            anybot_core::check_model_entry(&text(m, "model"), &text(m, "thinking"))
                .map_err(Error::BadBotText)?;
        }
        let dir = self.pack_data_dir();
        for r in pack
            .get("rules")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            rule_from(r, Some(&dir))?;
        }
        Ok(())
    }

    fn pack_data_dir(&self) -> String {
        self.path()
            .parent()
            .map_or_else(String::new, |p| p.to_string_lossy().into_owned())
    }

    /// The service a pack's model names: the id if it is still here, else a
    /// service of that name and protocol; none if this computer has no such one.
    async fn find_provider(&self, m: &Value) -> Result<Option<i64>> {
        if let Some(id) = m.get("provider_id").and_then(Value::as_i64)
            && self.get_provider(id).await?.is_some()
        {
            return Ok(Some(id));
        }
        let p = m.get("provider").cloned().unwrap_or(Value::Null);
        let (name, protocol) = (text(&p, "name"), text(&p, "protocol"));
        let all = self.list_providers().await?;
        Ok(all
            .iter()
            .find(|x| x.name.eq_ignore_ascii_case(&name) && x.protocol == protocol)
            .map(|x| x.id))
    }

    /// Make a new Bot from a pack. Models whose service is not here are left
    /// out (the Bot has to be given one).
    pub async fn import_bot(&self, pack: &Value, how: PackUse) -> Result<Bot> {
        self.check_pack(pack)?;
        let b = &pack["bot"];
        let name = format!("{}{}", text(b, "name").trim(), how.suffix);
        let keep = anybot_core::NAME_MAX;
        let name = self
            .free_name(&name.chars().take(keep).collect::<String>(), &how.numbered)
            .await?;
        let face = Face::from_json(&b["face"]).map_err(|_| bad("pack_broken"))?;
        let bot = self
            .create_bot(NewBot {
                name,
                description: text(b, "description"),
                instructions: text(b, "instructions"),
                face,
                pinned: false,
                sort: None,
                group_id: how.group_id,
            })
            .await?;
        let actor = "import";
        let settings = pack.get("settings").and_then(Value::as_object);
        for (k, v) in settings.into_iter().flatten().filter(|(k, _)| !cut(k)) {
            self.set_setting(k, Target::Bot(bot.id), v.clone(), actor)
                .await?;
        }
        if how.foreign {
            let rules = json!("rules");
            self.set_setting("bot.permission_mode", Target::Bot(bot.id), rules, actor)
                .await?;
        }
        let mut models = Vec::new();
        let listed = pack.get("models").and_then(Value::as_array);
        for m in listed.into_iter().flatten().take(4) {
            match self.find_provider(m).await? {
                Some(provider_id) => {
                    let rank = i64::try_from(models.len()).unwrap_or(0);
                    models.push(BotModel {
                        rank,
                        provider_id,
                        model: text(m, "model"),
                        thinking: text(m, "thinking"),
                    });
                }
                // without its main model a fallback would take the main one's place
                None if models.is_empty() => break,
                None => {}
            }
        }
        if !models.is_empty() {
            self.set_bot_models(bot.id, models).await?;
        }
        if let Some(rules) = pack.get("rules").and_then(Value::as_array) {
            let dir = self.pack_data_dir();
            let own = how.foreign.then_some(dir.as_str());
            for old in self.gate_all_rules(bot.id).await? {
                self.gate_delete_rule(old.id).await?;
            }
            for r in rules {
                self.gate_add_rule(bot.id, rule_from(r, own)?).await?;
            }
        }
        self.get_bot(bot.id).await?.ok_or(Error::NoSuchBot(bot.id))
    }

    /// A copy of a Bot: same settings, models and rules; no conversations, no memory.
    pub async fn copy_bot(&self, id: i64, suffix: &str, numbered: &str) -> Result<Bot> {
        let original = self.get_bot(id).await?.ok_or(Error::NoSuchBot(id))?;
        let pack = self.export_bot(id, false).await?;
        let how = PackUse {
            foreign: false,
            suffix: suffix.to_owned(),
            group_id: original.group_id,
            numbered: numbered.to_owned(),
        };
        self.import_bot(&pack, how).await
    }
}
