//! The machines: the host, the hands that paired with it, the pairing code, and the machine a conversation works on.

mod bot;

use rusqlite::{OptionalExtension, Row, params};
use sha2::{Digest, Sha256};

use crate::Db;
use crate::error::Result;
use crate::settings::now_ms;

/// How long a pairing code holds (FR-mach-4).
pub const PAIR_TTL_MS: i64 = 10 * 60 * 1000;
/// Wrong guesses that burn the open code (NFR-mach-4).
pub const PAIR_MAX_FAILS: i64 = 5;
/// The host is always this row.
pub const HOST_ID: i64 = 1;

/// One machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Machine {
    /// Row id; machines are named by it in rules and records.
    pub id: i64,
    /// Name shown in the pages.
    pub name: String,
    /// What the user can say instead of the name (`build`, `NAS`).
    pub alias: String,
    /// Whether this is the host.
    pub is_host: bool,
    /// Fingerprint of the host's certificate authority it paired with.
    pub fingerprint: String,
    /// What it reported it can do (JSON).
    pub caps_json: String,
    /// The AnyBot version it runs.
    pub version: String,
    /// Whether its version cannot work with the host's.
    pub needs_update: bool,
    /// Last heartbeat, milliseconds since the epoch.
    pub last_seen_ms: Option<i64>,
    /// When it paired.
    pub created_ms: i64,
}

const COLUMNS: &str = "id, name, alias, is_host, fingerprint, caps_json, version, needs_update, last_seen_ms, created_ms";

fn from_row(r: &Row<'_>) -> rusqlite::Result<Machine> {
    Ok(Machine {
        id: r.get(0)?,
        name: r.get(1)?,
        alias: r.get(2)?,
        is_host: r.get::<_, i64>(3)? != 0,
        fingerprint: r.get(4)?,
        caps_json: r.get(5)?,
        version: r.get(6)?,
        needs_update: r.get::<_, i64>(7)? != 0,
        last_seen_ms: r.get(8)?,
        created_ms: r.get(9)?,
    })
}

/// How a machine is written in rules, arguments and records: `host`, or its row id.
pub fn machine_ref(id: i64) -> String {
    if id == HOST_ID {
        "host".to_owned()
    } else {
        id.to_string()
    }
}

/// The row id of what [`machine_ref`] wrote; `None` for `*` and anything else.
pub fn parse_machine_ref(text: &str) -> Option<i64> {
    if text == "host" {
        return Some(HOST_ID);
    }
    text.parse::<i64>().ok().filter(|id| *id > HOST_ID)
}

/// The sha256 hex of `text`: how codes and keys are kept.
pub fn hash_text(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Why a pairing code was not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairError {
    /// No code is open, or it ran out, or it was burnt by wrong guesses.
    Closed,
    /// A code is open and this is not it.
    Wrong,
}

impl Db {
    /// Name the host after this computer the first time (FR-mach-3).
    pub async fn ensure_host_name(&self, name: String) -> Result<()> {
        self.write(move |c| {
            c.execute(
                "UPDATE machines SET name = ?1, created_ms = ?2 WHERE id = ?3 AND name = ''",
                params![name, now_ms(), HOST_ID],
            )?;
            Ok(())
        })
        .await
    }

    /// The machines that are not removed, the host first.
    pub async fn list_machines(&self) -> Result<Vec<Machine>> {
        self.read(|c| {
            let sql = format!(
                "SELECT {COLUMNS} FROM machines WHERE removed_ms IS NULL ORDER BY is_host DESC, id"
            );
            let mut st = c.prepare(&sql)?;
            let rows = st.query_map([], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// One machine that is not removed.
    pub async fn get_machine(&self, id: i64) -> Result<Option<Machine>> {
        self.read(move |c| {
            let sql =
                format!("SELECT {COLUMNS} FROM machines WHERE id = ?1 AND removed_ms IS NULL");
            Ok(c.query_row(&sql, [id], from_row).optional()?)
        })
        .await
    }

    /// The machine whose key hashes to `key_hash` (a removed machine's key is gone).
    pub async fn machine_by_key(&self, key_hash: &str) -> Result<Option<Machine>> {
        let hash = key_hash.to_owned();
        self.read(move |c| {
            let sql = format!(
                "SELECT {COLUMNS} FROM machines WHERE key_hash = ?1 AND removed_ms IS NULL"
            );
            Ok(c.query_row(&sql, [hash], from_row).optional()?)
        })
        .await
    }

    /// Open a pairing code, replacing the one that was open (FR-mach-4).
    pub async fn open_pair_code(&self, code: &str) -> Result<i64> {
        let hash = hash_text(code);
        let expires = now_ms() + PAIR_TTL_MS;
        self.write(move |c| {
            c.execute(
                "INSERT INTO machine_pair (id, code_hash, expires_ms, fails) VALUES (1, ?1, ?2, 0)
                 ON CONFLICT (id) DO UPDATE SET code_hash = ?1, expires_ms = ?2, fails = 0",
                params![hash, expires],
            )?;
            Ok(expires)
        })
        .await
    }

    /// Use the open code: right once, and it is gone. Five wrong guesses
    /// burn it, and an old one is no good (NFR-mach-4).
    pub async fn take_pair_code(
        &self,
        code: &str,
        now: i64,
    ) -> Result<std::result::Result<(), PairError>> {
        let hash = hash_text(code);
        self.write(move |c| {
            let row: Option<(String, i64, i64)> = c
                .query_row(
                    "SELECT code_hash, expires_ms, fails FROM machine_pair WHERE id = 1",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            let Some((want, expires, fails)) = row else {
                return Ok(Err(PairError::Closed));
            };
            if now > expires {
                c.execute("DELETE FROM machine_pair", [])?;
                return Ok(Err(PairError::Closed));
            }
            if want != hash {
                if fails + 1 >= PAIR_MAX_FAILS {
                    c.execute("DELETE FROM machine_pair", [])?;
                } else {
                    c.execute("UPDATE machine_pair SET fails = fails + 1", [])?;
                }
                return Ok(Err(PairError::Wrong));
            }
            c.execute("DELETE FROM machine_pair", [])?;
            Ok(Ok(()))
        })
        .await
    }

    /// Take a paired hand in; its key is kept as a hash only (FR-mach-5).
    pub async fn add_machine(
        &self,
        name: String,
        key_hash: String,
        fingerprint: String,
        caps_json: String,
        version: String,
    ) -> Result<i64> {
        self.write(move |c| {
            c.execute(
                "INSERT INTO machines (name, key_hash, fingerprint, caps_json, version, created_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![name, key_hash, fingerprint, caps_json, version, now_ms()],
            )?;
            Ok(c.last_insert_rowid())
        })
        .await
    }

    /// Change the name and alias of a machine. Whether it exists.
    pub async fn rename_machine(&self, id: i64, name: String, alias: String) -> Result<bool> {
        self.write(move |c| {
            let n = c.execute(
                "UPDATE machines SET name = ?2, alias = ?3 WHERE id = ?1 AND removed_ms IS NULL",
                params![id, name, alias],
            )?;
            Ok(n == 1)
        })
        .await
    }

    /// Remove a hand: its key stops working at once (FR-mach-9). The host cannot be removed.
    pub async fn remove_machine(&self, id: i64) -> Result<bool> {
        self.write(move |c| {
            let tx = c.transaction()?;
            let n = tx.execute(
                "UPDATE machines SET removed_ms = ?2, key_hash = NULL
                 WHERE id = ?1 AND is_host = 0 AND removed_ms IS NULL",
                params![id, now_ms()],
            )?;
            // conversations that worked there go back to the Bot's default
            tx.execute(
                "UPDATE threads SET machine_id = NULL WHERE machine_id = ?1",
                [id],
            )?;
            tx.commit()?;
            Ok(n == 1)
        })
        .await
    }

    /// What a hand reported when it connected.
    pub async fn set_machine_caps(
        &self,
        id: i64,
        caps_json: String,
        version: String,
        needs_update: bool,
    ) -> Result<()> {
        self.write(move |c| {
            c.execute(
                "UPDATE machines SET caps_json = ?2, version = ?3, needs_update = ?4 WHERE id = ?1",
                params![id, caps_json, version, needs_update],
            )?;
            Ok(())
        })
        .await
    }

    /// A heartbeat arrived.
    pub async fn touch_machine(&self, id: i64, at_ms: i64) -> Result<()> {
        self.write(move |c| {
            c.execute(
                "UPDATE machines SET last_seen_ms = ?2 WHERE id = ?1",
                params![id, at_ms],
            )?;
            Ok(())
        })
        .await
    }

    /// The machine whose name or alias is `text`, ignoring case (FR-mach-12).
    pub async fn find_machine(&self, text: &str) -> Result<Option<Machine>> {
        let want = text.trim().to_lowercase();
        Ok(self.list_machines().await?.into_iter().find(|m| {
            m.name.to_lowercase() == want || (!m.alias.is_empty() && m.alias.to_lowercase() == want)
        }))
    }

    /// The machine this conversation works on now, if it was ever switched.
    pub async fn thread_machine(&self, thread_id: i64) -> Result<Option<i64>> {
        self.read(move |c| {
            Ok(c.query_row(
                "SELECT t.machine_id FROM threads t
                 JOIN machines m ON m.id = t.machine_id AND m.removed_ms IS NULL
                 WHERE t.id = ?1",
                [thread_id],
                |r| r.get(0),
            )
            .optional()?)
        })
        .await
    }

    /// Switch the machine of a conversation.
    pub async fn set_thread_machine(&self, thread_id: i64, machine_id: Option<i64>) -> Result<()> {
        self.write(move |c| {
            c.execute(
                "UPDATE threads SET machine_id = ?2 WHERE id = ?1",
                params![thread_id, machine_id],
            )?;
            Ok(())
        })
        .await
    }
}

#[cfg(test)]
#[path = "machines_tests.rs"]
mod tests;
