//! Reading secrets without their values: the list and one by id.

use rusqlite::OptionalExtension;

use super::{LastUse, SecretInfo};
use crate::Db;
use crate::error::Result;
use crate::secrets::Vault;

const SELECT: &str =
    "SELECT s.id, s.kind, s.name, s.env_name, s.hint, s.bots_json, s.created_ms, s.updated_ms,
        s.last_used_ms, s.last_used_by, s.last_used_for,
        (SELECT group_concat(name, char(31)) FROM providers WHERE key_secret_id = s.id),
        EXISTS (SELECT 1 FROM https_certs WHERE key_secret_id = s.id),
        EXISTS (SELECT 1 FROM push_vapid WHERE secret_id = s.id),
        s.meta_json
     FROM secrets s";

fn info_of(r: &rusqlite::Row<'_>) -> rusqlite::Result<SecretInfo> {
    let bots: String = r.get(5)?;
    let last: Option<i64> = r.get(8)?;
    let services: Option<String> = r.get(11)?;
    let mut used_by: Vec<String> = services
        .iter()
        .flat_map(|s| s.split('\u{1f}'))
        .map(|n| anybot_core::coded("used_by_service", &[("name", n)]))
        .collect();
    if r.get::<_, bool>(12)? {
        used_by.push(anybot_core::coded("used_by_https", &[]));
    }
    if r.get::<_, bool>(13)? {
        used_by.push(anybot_core::coded("used_by_push", &[]));
    }
    Ok(SecretInfo {
        id: r.get(0)?,
        kind: r.get(1)?,
        name: r.get(2)?,
        env_name: r.get(3)?,
        hint: r.get(4)?,
        meta: serde_json::from_str(&r.get::<_, String>(14)?).unwrap_or_default(),
        bots: serde_json::from_str(&bots).unwrap_or_default(),
        created_ms: r.get(6)?,
        updated_ms: r.get(7)?,
        last_used: last.map(|at_ms| LastUse {
            at_ms,
            by: r
                .get::<_, Option<String>>(9)
                .ok()
                .flatten()
                .unwrap_or_default(),
            purpose: r
                .get::<_, Option<String>>(10)
                .ok()
                .flatten()
                .unwrap_or_default(),
        }),
        used_by,
    })
}

impl Vault {
    /// All secrets, newest first, without values.
    pub async fn list_secrets(&self, db: &Db) -> Result<Vec<SecretInfo>> {
        db.read(|c| {
            let mut st = c.prepare(&format!("{SELECT} ORDER BY s.id DESC"))?;
            let rows = st.query_map([], info_of)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// One secret without its value.
    pub async fn secret_info(&self, db: &Db, id: i64) -> Result<Option<SecretInfo>> {
        db.read(move |c| {
            Ok(
                c.query_row(&format!("{SELECT} WHERE s.id = ?1"), [id], info_of)
                    .optional()?,
            )
        })
        .await
    }
}

#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;
