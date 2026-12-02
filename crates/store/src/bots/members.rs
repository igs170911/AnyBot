//! Group chats: a Bot row of kind `group` and the ordered list of its members.

use rusqlite::{Connection, params};
use serde_json::json;

use super::{Bot, load, log, name_taken};
use crate::Db;
use crate::error::{Error, Result};
use crate::settings::now_ms;

/// Name given to a new group chat.
const DEFAULT_NAME_KEY: &str = "default.group_name";
const NUMBERED_NAME_KEY: &str = "default.group_name_n";

/// A group's members must be live Bots (not groups, not deleted), listed once.
fn check_members(conn: &Connection, members: &[i64]) -> Result<()> {
    for (i, id) in members.iter().enumerate() {
        let live = load(conn, *id)?.is_some_and(|b| b.kind == "bot" && b.deleted_ms.is_none());
        if !live || members[..i].contains(id) {
            return Err(Error::BadMembers);
        }
    }
    Ok(())
}

/// `群組聊天`, or `群組聊天（2）`, … the first one not taken.
fn free_name(conn: &Connection) -> Result<String> {
    let first = anybot_core::text(anybot_core::Lang::ZhTw, DEFAULT_NAME_KEY);
    if !name_taken(conn, first, 0)? {
        return Ok(first.to_owned());
    }
    let mut n = 2;
    loop {
        let name = anybot_core::render(
            anybot_core::Lang::ZhTw,
            NUMBERED_NAME_KEY,
            &[("n", &n.to_string())],
        );
        if !name_taken(conn, &name, 0)? {
            return Ok(name);
        }
        n += 1;
    }
}

fn replace_members(conn: &Connection, chat: i64, members: &[i64]) -> Result<()> {
    conn.execute("DELETE FROM group_members WHERE chat_id = ?1", [chat])?;
    for (rank, bot) in (0_i64..).zip(members) {
        conn.execute(
            "INSERT INTO group_members (chat_id, bot_id, rank) VALUES (?1, ?2, ?3)",
            params![chat, bot, rank],
        )?;
    }
    Ok(())
}

fn read_members(conn: &Connection, chat: i64) -> Result<Vec<i64>> {
    let mut stmt =
        conn.prepare_cached("SELECT bot_id FROM group_members WHERE chat_id = ?1 ORDER BY rank")?;
    let rows = stmt.query_map([chat], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

impl Db {
    /// Make a group chat. Without `members` it starts with the first three
    /// live Bots; fewer than two Bots to choose from is refused. Without a
    /// `name` it is called `群組聊天`, numbered if that is taken.
    pub async fn create_group_chat(
        &self,
        name: Option<String>,
        members: Option<Vec<i64>>,
    ) -> Result<Bot> {
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let members = match members {
                Some(m) => m,
                None => {
                    let mut stmt = conn.prepare_cached(
                        "SELECT id FROM bots WHERE kind = 'bot' AND deleted_ms IS NULL
                         ORDER BY sort, id LIMIT 3",
                    )?;
                    let rows = stmt.query_map([], |r| r.get(0))?;
                    rows.collect::<rusqlite::Result<Vec<i64>>>()?
                }
            };
            if members.len() < 2 {
                return Err(Error::GroupTooSmall);
            }
            check_members(conn, &members)?;
            let name = match name {
                Some(n) if name_taken(conn, &n, 0)? => return Err(Error::BotNameTaken(n)),
                Some(n) => n,
                None => free_name(conn)?,
            };
            let face = anybot_core::face_from_name(&name).to_json().to_string();
            let tx = conn.transaction()?;
            tx.execute(
                "INSERT INTO bots (name, description, instructions, face_json, pinned, sort, created_ms, kind)
                 VALUES (?1, '', '', ?2, 1, (SELECT COALESCE(MAX(sort) + 1, 0) FROM bots), ?3, 'group')",
                params![name, face, now_ms()],
            )?;
            let id = tx.last_insert_rowid();
            replace_members(&tx, id, &members)?;
            tx.commit()?;
            let body = json!({ "bot_id": id, "name": name, "kind": "group" });
            log(conn, &notify, "bot.created", id, &body)?;
            load(conn, id)?.ok_or(Error::NoSuchBot(id))
        })
        .await
    }

    /// Members of a group chat in speaking order. Empty for a plain Bot.
    pub async fn group_members(&self, chat: i64) -> Result<Vec<i64>> {
        self.read(move |conn| read_members(conn, chat)).await
    }

    /// Every group's members, as `(chat id, member ids in order)`.
    pub async fn all_group_members(&self) -> Result<Vec<(i64, Vec<i64>)>> {
        self.read(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT chat_id, bot_id FROM group_members ORDER BY chat_id, rank",
            )?;
            let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
            let mut out: Vec<(i64, Vec<i64>)> = Vec::new();
            for row in rows {
                let (chat, bot) = row?;
                match out.last_mut() {
                    Some((c, v)) if *c == chat => v.push(bot),
                    _ => out.push((chat, vec![bot])),
                }
            }
            Ok(out)
        })
        .await
    }

    /// Replace a group's members; the array order is the speaking order.
    /// `false` if there is no such live group.
    pub async fn set_group_members(&self, chat: i64, members: Vec<i64>) -> Result<bool> {
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let is_group =
                load(conn, chat)?.is_some_and(|b| b.kind == "group" && b.deleted_ms.is_none());
            if !is_group {
                return Ok(false);
            }
            check_members(conn, &members)?;
            let tx = conn.transaction()?;
            replace_members(&tx, chat, &members)?;
            tx.commit()?;
            let body = json!({ "bot_id": chat, "members": members });
            log(conn, &notify, "group.members_changed", chat, &body)?;
            Ok(true)
        })
        .await
    }
}

#[cfg(test)]
#[path = "members_tests.rs"]
mod tests;
