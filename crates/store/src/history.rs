//! The change history of a Bot and of the system settings, and putting a change back.

#[cfg(test)]
mod tests;

use anybot_core::Face;
use rusqlite::params;
use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::{BotModel, Db, NewBot};

/// The fields of a Bot that the history lists (placement is not a change of the Bot).
const FIELDS: [&str; 4] = ["name", "description", "instructions", "face"];

/// One change: what it was before and after.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// The event that recorded it; the id to put it back with.
    pub seq: u64,
    /// When, milliseconds since the Unix epoch.
    pub at_ms: i64,
    /// Who: `device:<id>`, `bot`, `import`…
    pub actor: String,
    /// `setting`, `field` (name, description, instructions, face) or `models`.
    pub kind: &'static str,
    /// The setting key, the field name, or `models`.
    pub key: String,
    /// The value before (`null` when there was none).
    pub before: Value,
    /// The value after (`null` when it was removed).
    pub after: Value,
    /// Whether the event holds enough to put it back.
    pub restorable: bool,
}

fn parse(body: &str) -> Value {
    serde_json::from_str(body).unwrap_or(Value::Null)
}

/// The changes one event holds, in the order they are shown.
fn changes_of(seq: u64, at_ms: i64, actor: &str, kind: &str, body: &Value) -> Vec<Change> {
    let make = |kind, key: String, before: Value, after: Value, restorable| Change {
        seq,
        at_ms,
        actor: actor.to_owned(),
        kind,
        key,
        before,
        after,
        restorable,
    };
    let get = |k: &str| body.get(k).cloned().unwrap_or(Value::Null);
    match kind {
        "setting.changed" => vec![make(
            "setting",
            get("key").as_str().unwrap_or_default().to_owned(),
            get("before"),
            get("after"),
            true,
        )],
        "bot.models_changed" => {
            let ok = body.get("before").is_some();
            vec![make(
                "models",
                "models".to_owned(),
                get("before"),
                get("after"),
                ok,
            )]
        }
        "bot.changed" => {
            let (before, after) = (get("before"), get("after"));
            let named: Vec<&str> = body["fields"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            FIELDS
                .iter()
                .filter(|f| named.contains(f))
                .map(|f| {
                    let (b, a) = (before.get(*f).cloned(), after.get(*f).cloned());
                    make(
                        "field",
                        (*f).to_owned(),
                        b.clone().unwrap_or(Value::Null),
                        a.unwrap_or(Value::Null),
                        b.is_some(),
                    )
                })
                .collect()
        }
        _ => Vec::new(),
    }
}

impl Db {
    async fn history_rows(
        &self,
        sql: &'static str,
        arg: Option<i64>,
        limit: u32,
    ) -> Result<Vec<Change>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(sql)?;
            let map = |r: &rusqlite::Row<'_>| {
                Ok((
                    r.get::<_, u64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            };
            let rows = match arg {
                Some(id) => stmt
                    .query_map(params![id, limit], map)?
                    .collect::<rusqlite::Result<Vec<_>>>()?,
                None => stmt
                    .query_map(params![limit], map)?
                    .collect::<rusqlite::Result<Vec<_>>>()?,
            };
            let mut out = Vec::new();
            for (seq, at, actor, kind, body) in rows {
                out.extend(changes_of(seq, at, &actor, &kind, &parse(&body)));
            }
            Ok(out)
        })
        .await
    }

    /// The latest changes of one Bot (its settings, name, text, face and models), newest first.
    pub async fn bot_history(&self, bot_id: i64, limit: u32) -> Result<Vec<Change>> {
        self.history_rows(
            "SELECT seq, at_ms, actor, kind, body FROM events
              WHERE bot_id = ?1 AND (kind IN ('bot.changed', 'bot.models_changed')
                 OR (kind = 'setting.changed' AND json_extract(body, '$.scope') = 'bot'))
              ORDER BY seq DESC LIMIT ?2",
            Some(bot_id),
            limit,
        )
        .await
    }

    /// The latest changes of the system settings, newest first.
    pub async fn system_history(&self, limit: u32) -> Result<Vec<Change>> {
        self.history_rows(
            "SELECT seq, at_ms, actor, kind, body FROM events
              WHERE kind = 'setting.changed' AND json_extract(body, '$.scope') = 'system'
              ORDER BY seq DESC LIMIT ?1",
            None,
            limit,
        )
        .await
    }

    async fn event_body(&self, seq: u64, kinds: &[&str]) -> Result<(String, Value, Option<i64>)> {
        let found = self.read_since(seq.saturating_sub(1), 1).await?;
        let ev = found
            .into_iter()
            .find(|e| e.seq == seq && kinds.contains(&e.data.kind.as_str()))
            .ok_or(Error::NoSuchChange(seq))?;
        Ok((ev.data.kind, parse(&ev.data.body), ev.data.bot_id))
    }

    /// Put one logged change back; this is logged too. `key` picks the field of
    /// a Bot change that held several.
    pub async fn revert_change(&self, seq: u64, key: Option<&str>, actor: &str) -> Result<()> {
        let kinds = ["setting.changed", "bot.changed", "bot.models_changed"];
        let (kind, body, bot) = self.event_body(seq, &kinds).await?;
        let none = || Error::NoSuchChange(seq);
        match kind.as_str() {
            "setting.changed" => {
                self.revert_setting(seq, actor).await?;
            }
            "bot.models_changed" => {
                let before = body
                    .get("before")
                    .and_then(Value::as_array)
                    .ok_or_else(none)?;
                let models = before
                    .iter()
                    .zip(0_i64..)
                    .map(|(m, rank)| BotModel {
                        rank,
                        provider_id: m["provider_id"].as_i64().unwrap_or(0),
                        model: m["model"].as_str().unwrap_or_default().to_owned(),
                        thinking: m["thinking"].as_str().unwrap_or("auto").to_owned(),
                    })
                    .collect();
                self.set_bot_models(bot.ok_or_else(none)?, models).await?;
            }
            _ => {
                let id = bot.ok_or_else(none)?;
                let field = key.filter(|k| FIELDS.contains(k)).ok_or_else(none)?;
                let value = body["before"].get(field).cloned().ok_or_else(none)?;
                let old = self.get_bot(id).await?.ok_or(Error::NoSuchBot(id))?;
                let mut next = NewBot {
                    name: old.name,
                    description: old.description,
                    instructions: old.instructions,
                    face: old.face,
                    pinned: old.pinned,
                    sort: Some(old.sort),
                    group_id: old.group_id,
                };
                let text = value.as_str().unwrap_or_default().to_owned();
                match field {
                    "name" => next.name = text,
                    "description" => next.description = text,
                    "instructions" => next.instructions = text,
                    _ => next.face = Face::from_json(&value).map_err(|_| none())?,
                }
                self.update_bot(id, next).await?;
            }
        }
        Ok(())
    }

    /// Models as text for the history: `service · model`; the id is gone with its service.
    pub async fn model_labels(&self, list: &Value) -> Vec<String> {
        let mut out = Vec::new();
        for m in list.as_array().into_iter().flatten() {
            let id = m["provider_id"].as_i64().unwrap_or(0);
            let name = match self.get_provider(id).await {
                Ok(Some(p)) => p.name,
                _ => String::new(),
            };
            out.push(format!(
                "{name} · {}",
                m["model"].as_str().unwrap_or_default()
            ));
        }
        out
    }
}

/// The history as plain JSON for the API.
pub fn change_json(c: &Change, before: &Value, after: &Value) -> Value {
    json!({
        "seq": c.seq, "at_ms": c.at_ms, "actor": c.actor, "kind": c.kind,
        "key": c.key, "before": before, "after": after, "restorable": c.restorable,
    })
}
