//! Bots: name, instructions, face, and the models each one uses.

mod members;
pub mod purge;
#[cfg(test)]
mod tests;

use anybot_core::Face;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::json;

use crate::error::{Error, Result};
use crate::events::insert_in;
use crate::settings::now_ms;
use crate::{Db, NewEvent};

/// A Bot as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bot {
    /// Row id.
    pub id: i64,
    /// Unique among Bots that are not deleted, ignoring case.
    pub name: String,
    /// One short line.
    pub description: String,
    /// What the Bot is told to be.
    pub instructions: String,
    /// Pixel face.
    pub face: Face,
    /// Shown in the left rail.
    pub pinned: bool,
    /// Order in lists, smallest first.
    pub sort: i64,
    /// Creation time, milliseconds since the Unix epoch.
    pub created_ms: i64,
    /// When it was deleted, if it was.
    pub deleted_ms: Option<i64>,
    /// The rail section it sits in, if any.
    pub group_id: Option<i64>,
    /// `bot`, or `group` for a group chat (which has members, no model).
    pub kind: String,
}

/// Editable fields of a Bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewBot {
    /// Name; must not be taken.
    pub name: String,
    /// One short line.
    pub description: String,
    /// Instructions.
    pub instructions: String,
    /// Pixel face.
    pub face: Face,
    /// Shown in the left rail.
    pub pinned: bool,
    /// Order in lists; `None` puts a new Bot last.
    pub sort: Option<i64>,
    /// The rail section it sits in; must exist.
    pub group_id: Option<i64>,
}

/// One model a Bot may use; rank 0 is the main one, 1 to 3 are fallbacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotModel {
    /// 0 for main, 1 to 3 for fallbacks.
    pub rank: i64,
    /// The service it lives on.
    pub provider_id: i64,
    /// Model id as the service names it.
    pub model: String,
    /// `auto`, `fast`, `balanced` or `deep`.
    pub thinking: String,
}

const COLUMNS: &str = "id, name, description, instructions, face_json, pinned, sort, created_ms, deleted_ms, group_id, kind";

fn from_row(r: &Row<'_>) -> rusqlite::Result<Bot> {
    let face: String = r.get(4)?;
    let face = serde_json::from_str(&face)
        .ok()
        .and_then(|v| Face::from_json(&v).ok())
        .unwrap_or_else(|| anybot_core::face_from_name(""));
    Ok(Bot {
        id: r.get(0)?,
        name: r.get(1)?,
        description: r.get(2)?,
        instructions: r.get(3)?,
        face,
        pinned: r.get::<_, i64>(5)? != 0,
        sort: r.get(6)?,
        created_ms: r.get(7)?,
        deleted_ms: r.get(8)?,
        group_id: r.get(9)?,
        kind: r.get(10)?,
    })
}

fn load(conn: &Connection, id: i64) -> Result<Option<Bot>> {
    Ok(conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM bots WHERE id = ?1"),
            [id],
            from_row,
        )
        .optional()?)
}

/// A Bot may only be put into a section that exists.
fn check_group(conn: &Connection, group_id: Option<i64>) -> Result<()> {
    let Some(g) = group_id else { return Ok(()) };
    let found = conn
        .query_row("SELECT 1 FROM bot_groups WHERE id = ?1", [g], |_| Ok(()))
        .optional()?;
    found.ok_or(Error::NoSuchGroup(g))
}

/// Every way in (API, tools, import) goes through here: out-of-range text is refused.
fn check_text(b: &NewBot) -> Result<()> {
    anybot_core::check_bot_text(&b.name, &b.description, &b.instructions).map_err(Error::BadBotText)
}

fn name_taken(conn: &Connection, name: &str, except: i64) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM bots WHERE name = ?1 COLLATE NOCASE AND deleted_ms IS NULL AND id != ?2",
            params![name, except],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Append an event about a Bot in its own transaction.
fn log(
    conn: &mut Connection,
    notify: &tokio::sync::broadcast::Sender<u64>,
    kind: &str,
    id: i64,
    body: &serde_json::Value,
) -> Result<()> {
    let tx = conn.transaction()?;
    let mut e = NewEvent::new(kind, "user", body.to_string());
    e.bot_id = Some(id);
    let (seq, _) = insert_in(&tx, &e)?;
    tx.commit()?;
    let _ = notify.send(seq);
    Ok(())
}

impl Db {
    /// Bots in list order; deleted ones only if `deleted` is set.
    pub async fn list_bots(&self, deleted: bool) -> Result<Vec<Bot>> {
        self.read(move |conn| {
            let sql = format!(
                "SELECT {COLUMNS} FROM bots WHERE (deleted_ms IS NOT NULL) = ?1 ORDER BY sort, id"
            );
            let mut stmt = conn.prepare_cached(&sql)?;
            let rows = stmt.query_map([deleted], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// One Bot, deleted or not.
    pub async fn get_bot(&self, id: i64) -> Result<Option<Bot>> {
        self.read(move |conn| load(conn, id)).await
    }

    /// Add a Bot.
    pub async fn create_bot(&self, b: NewBot) -> Result<Bot> {
        let notify = self.inner.notify.clone();
        check_text(&b)?;
        self.write(move |conn| {
            if name_taken(conn, &b.name, 0)? {
                return Err(Error::BotNameTaken(b.name));
            }
            check_group(conn, b.group_id)?;
            let sort = match b.sort {
                Some(s) => s,
                None => conn.query_row("SELECT COALESCE(MAX(sort) + 1, 0) FROM bots", [], |r| {
                    r.get(0)
                })?,
            };
            conn.execute(
                "INSERT INTO bots (name, description, instructions, face_json, pinned, sort, created_ms, group_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    b.name,
                    b.description,
                    b.instructions,
                    b.face.to_json().to_string(),
                    b.pinned,
                    sort,
                    now_ms(),
                    b.group_id
                ],
            )?;
            let id = conn.last_insert_rowid();
            log(conn, &notify, "bot.created", id, &json!({ "bot_id": id, "name": b.name }))?;
            load(conn, id)?.ok_or(Error::NoSuchBot(id))
        })
        .await
    }

    /// Replace the editable fields of a Bot. `None` if there is no such Bot.
    pub async fn update_bot(&self, id: i64, b: NewBot) -> Result<Option<Bot>> {
        let notify = self.inner.notify.clone();
        check_text(&b)?;
        self.write(move |conn| {
            let Some(old) = load(conn, id)? else {
                return Ok(None);
            };
            if old.deleted_ms.is_none() && name_taken(conn, &b.name, id)? {
                return Err(Error::BotNameTaken(b.name));
            }
            check_group(conn, b.group_id)?;
            conn.execute(
                "UPDATE bots SET name = ?1, description = ?2, instructions = ?3, face_json = ?4,
                   pinned = ?5, sort = ?6, group_id = ?7 WHERE id = ?8",
                params![
                    b.name,
                    b.description,
                    b.instructions,
                    b.face.to_json().to_string(),
                    b.pinned,
                    b.sort.unwrap_or(old.sort),
                    b.group_id,
                    id
                ],
            )?;
            let body = json!({
                "bot_id": id,
                "name": b.name,
                "fields": changed_fields(&old, &b),
                "before": field_values(&old),
                "after": field_values(&Bot { name: b.name.clone(), description: b.description.clone(), instructions: b.instructions.clone(), face: b.face.clone(), pinned: b.pinned, group_id: b.group_id, sort: b.sort.unwrap_or(old.sort), ..old }),
            });
            log(conn, &notify, "bot.changed", id, &body)?;
            load(conn, id)
        })
        .await
    }

    /// Delete a Bot but keep its row, so it can be restored. `false` if there
    /// is no such live Bot.
    pub async fn delete_bot(&self, id: i64) -> Result<bool> {
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let tx = conn.transaction()?;
            let n = tx.execute(
                "UPDATE bots SET deleted_ms = ?1 WHERE id = ?2 AND deleted_ms IS NULL",
                params![now_ms(), id],
            )?;
            if n > 0 {
                tx.execute("DELETE FROM group_members WHERE bot_id = ?1", [id])?;
            }
            tx.commit()?;
            if n > 0 {
                let name = load(conn, id)?.map(|b| b.name).unwrap_or_default();
                log(
                    conn,
                    &notify,
                    "bot.deleted",
                    id,
                    &json!({ "bot_id": id, "name": name }),
                )?;
            }
            Ok(n > 0)
        })
        .await
    }

    /// Bring a deleted Bot back. Refused if its name was taken meanwhile.
    /// `None` if there is no such deleted Bot.
    pub async fn restore_bot(&self, id: i64) -> Result<Option<Bot>> {
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let Some(bot) = load(conn, id)?.filter(|b| b.deleted_ms.is_some()) else {
                return Ok(None);
            };
            if name_taken(conn, &bot.name, id)? {
                return Err(Error::BotNameTaken(bot.name));
            }
            conn.execute("UPDATE bots SET deleted_ms = NULL WHERE id = ?1", [id])?;
            log(
                conn,
                &notify,
                "bot.restored",
                id,
                &json!({ "bot_id": id, "name": bot.name }),
            )?;
            load(conn, id)
        })
        .await
    }

    /// The Bot's models, main first.
    pub async fn get_bot_models(&self, id: i64) -> Result<Vec<BotModel>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT rank, provider_id, model, thinking FROM bot_models WHERE bot_id = ?1 ORDER BY rank",
            )?;
            let rows = stmt.query_map([id], |r| {
                Ok(BotModel {
                    rank: r.get(0)?,
                    provider_id: r.get(1)?,
                    model: r.get(2)?,
                    thinking: r.get(3)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Replace the whole set of models: the first is the main one, up to three
    /// more are fallbacks. Every service must exist. `false` if no such Bot.
    pub async fn set_bot_models(&self, id: i64, models: Vec<BotModel>) -> Result<bool> {
        if models.len() > 4 {
            return Err(Error::TooManyModels);
        }
        for m in &models {
            anybot_core::check_model_entry(&m.model, &m.thinking).map_err(Error::BadBotText)?;
        }
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            if load(conn, id)?.is_none() {
                return Ok(false);
            }
            for m in &models {
                let known = conn
                    .query_row(
                        "SELECT 1 FROM providers WHERE id = ?1",
                        [m.provider_id],
                        |_| Ok(()),
                    )
                    .optional()?;
                if known.is_none() {
                    return Err(Error::NoSuchProvider(m.provider_id));
                }
            }
            let tx = conn.transaction()?;
            let before = model_rows(&tx, id)?;
            tx.execute("DELETE FROM bot_models WHERE bot_id = ?1", [id])?;
            for (rank, m) in (0_i64..).zip(&models) {
                tx.execute(
                    "INSERT INTO bot_models (bot_id, rank, provider_id, model, thinking)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![id, rank, m.provider_id, m.model, m.thinking],
                )?;
            }
            let mut e = NewEvent::new(
                "bot.models_changed",
                "user",
                json!({
                    "bot_id": id, "count": models.len(),
                    "before": before, "after": model_json(&models),
                })
                .to_string(),
            );
            e.bot_id = Some(id);
            let (seq, _) = insert_in(&tx, &e)?;
            tx.commit()?;
            let _ = notify.send(seq);
            Ok(true)
        })
        .await
    }
}

/// The values a change history shows and can put back.
fn field_values(b: &Bot) -> serde_json::Value {
    json!({
        "name": b.name, "description": b.description, "instructions": b.instructions,
        "face": b.face.to_json(), "pinned": b.pinned, "sort": b.sort, "group": b.group_id,
    })
}

fn model_json(models: &[BotModel]) -> serde_json::Value {
    models
        .iter()
        .map(|m| json!({ "provider_id": m.provider_id, "model": m.model, "thinking": m.thinking }))
        .collect()
}

fn model_rows(conn: &Connection, id: i64) -> Result<serde_json::Value> {
    let mut stmt = conn.prepare_cached(
        "SELECT rank, provider_id, model, thinking FROM bot_models WHERE bot_id = ?1 ORDER BY rank",
    )?;
    let rows = stmt.query_map([id], |r| {
        Ok(BotModel {
            rank: r.get(0)?,
            provider_id: r.get(1)?,
            model: r.get(2)?,
            thinking: r.get(3)?,
        })
    })?;
    Ok(model_json(&rows.collect::<rusqlite::Result<Vec<_>>>()?))
}

fn changed_fields(old: &Bot, new: &NewBot) -> Vec<&'static str> {
    let mut v = Vec::new();
    let mut note = |differs: bool, name| {
        if differs {
            v.push(name);
        }
    };
    note(old.name != new.name, "name");
    note(old.description != new.description, "description");
    note(old.instructions != new.instructions, "instructions");
    note(old.face != new.face, "face");
    note(old.pinned != new.pinned, "pinned");
    note(new.sort.is_some_and(|s| s != old.sort), "sort");
    note(old.group_id != new.group_id, "group");
    v
}
