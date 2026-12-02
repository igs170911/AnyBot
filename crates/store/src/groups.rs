//! Rail sections: named groups of Bots, in a user-chosen order.

#[cfg(test)]
mod tests;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::json;

use crate::error::{Error, Result};
use crate::events::insert_in;
use crate::settings::now_ms;
use crate::{Db, NewEvent};

/// A rail section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// Row id.
    pub id: i64,
    /// Unique, ignoring case; 1 to 20 characters.
    pub name: String,
    /// Order in the rail, smallest first.
    pub sort: i64,
    /// Creation time, milliseconds since the Unix epoch.
    pub created_ms: i64,
}

const MAX_NAME: usize = 20;

fn from_row(r: &Row<'_>) -> rusqlite::Result<Group> {
    Ok(Group {
        id: r.get(0)?,
        name: r.get(1)?,
        sort: r.get(2)?,
        created_ms: r.get(3)?,
    })
}

fn load(conn: &Connection, id: i64) -> Result<Option<Group>> {
    Ok(conn
        .query_row(
            "SELECT id, name, sort, created_ms FROM bot_groups WHERE id = ?1",
            [id],
            from_row,
        )
        .optional()?)
}

fn all(conn: &Connection) -> Result<Vec<Group>> {
    let mut stmt =
        conn.prepare_cached("SELECT id, name, sort, created_ms FROM bot_groups ORDER BY sort, id")?;
    let rows = stmt.query_map([], from_row)?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

/// The trimmed name, or an error if it is empty or too long.
fn checked(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err(Error::BadGroupName);
    }
    Ok(name.to_owned())
}

fn name_taken(conn: &Connection, name: &str, except: i64) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM bot_groups WHERE name = ?1 COLLATE NOCASE AND id != ?2",
            params![name, except],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Append an event about a section in its own transaction.
fn log(
    conn: &mut Connection,
    notify: &tokio::sync::broadcast::Sender<u64>,
    kind: &str,
    body: &serde_json::Value,
) -> Result<()> {
    let tx = conn.transaction()?;
    let (seq, _) = insert_in(&tx, &NewEvent::new(kind, "user", body.to_string()))?;
    tx.commit()?;
    let _ = notify.send(seq);
    Ok(())
}

impl Db {
    /// All sections in rail order.
    pub async fn list_groups(&self) -> Result<Vec<Group>> {
        self.read(all).await
    }

    /// Add a section after the others.
    pub async fn create_group(&self, name: &str) -> Result<Group> {
        let name = checked(name)?;
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            if name_taken(conn, &name, 0)? {
                return Err(Error::GroupNameTaken);
            }
            let sort: i64 = conn.query_row(
                "SELECT COALESCE(MAX(sort) + 1, 0) FROM bot_groups",
                [],
                |r| r.get(0),
            )?;
            conn.execute(
                "INSERT INTO bot_groups (name, sort, created_ms) VALUES (?1, ?2, ?3)",
                params![name, sort, now_ms()],
            )?;
            let id = conn.last_insert_rowid();
            log(
                conn,
                &notify,
                "group.created",
                &json!({ "group_id": id, "name": name }),
            )?;
            load(conn, id)?.ok_or(Error::NoSuchGroup(id))
        })
        .await
    }

    /// Rename a section. `None` if there is no such section.
    pub async fn rename_group(&self, id: i64, name: &str) -> Result<Option<Group>> {
        let name = checked(name)?;
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            if load(conn, id)?.is_none() {
                return Ok(None);
            }
            if name_taken(conn, &name, id)? {
                return Err(Error::GroupNameTaken);
            }
            conn.execute(
                "UPDATE bot_groups SET name = ?1 WHERE id = ?2",
                params![name, id],
            )?;
            log(
                conn,
                &notify,
                "group.renamed",
                &json!({ "group_id": id, "name": name }),
            )?;
            load(conn, id)
        })
        .await
    }

    /// Swap a section with its neighbour above (`up`) or below. Does nothing
    /// at the end of the list. `false` if there is no such section.
    pub async fn move_group(&self, id: i64, up: bool) -> Result<bool> {
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let groups = all(conn)?;
            let Some(at) = groups.iter().position(|g| g.id == id) else {
                return Ok(false);
            };
            let other = if up { at.checked_sub(1) } else { Some(at + 1) };
            let Some(other) = other.and_then(|i| groups.get(i)) else {
                return Ok(true);
            };
            let me = &groups[at];
            let tx = conn.transaction()?;
            tx.execute(
                "UPDATE bot_groups SET sort = ?1 WHERE id = ?2",
                params![other.sort, me.id],
            )?;
            tx.execute(
                "UPDATE bot_groups SET sort = ?1 WHERE id = ?2",
                params![me.sort, other.id],
            )?;
            let dir = if up { "up" } else { "down" };
            let body = json!({ "group_id": id, "move": dir });
            let e = NewEvent::new("group.moved", "user", body.to_string());
            let (seq, _) = insert_in(&tx, &e)?;
            tx.commit()?;
            let _ = notify.send(seq);
            Ok(true)
        })
        .await
    }

    /// Delete a section; its Bots stay, without a section. `false` if there
    /// is no such section.
    pub async fn delete_group(&self, id: i64) -> Result<bool> {
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let tx = conn.transaction()?;
            tx.execute("UPDATE bots SET group_id = NULL WHERE group_id = ?1", [id])?;
            let n = tx.execute("DELETE FROM bot_groups WHERE id = ?1", [id])?;
            let mut seq = None;
            if n > 0 {
                let body = json!({ "group_id": id });
                let e = NewEvent::new("group.deleted", "user", body.to_string());
                seq = Some(insert_in(&tx, &e)?.0);
            }
            tx.commit()?;
            if let Some(seq) = seq {
                let _ = notify.send(seq);
            }
            Ok(n > 0)
        })
        .await
    }
}
