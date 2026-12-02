//! Adding, changing and deleting secrets, each written to the activity log.

use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};

use super::{Kind, NewSecret, SecretPatch};
use crate::error::{Error, Result};
use crate::secrets::checks::{check_env, check_name, check_value, taken};
use crate::secrets::{Vault, kinds, seal};
use crate::settings::now_ms;
use crate::{Db, NewEvent};

/// What uses a secret, as a word for a log or a message (no translation needed).
fn plain_use(coded: &str) -> String {
    match anybot_core::decode(coded) {
        Some((code, params)) if code == "used_by_service" => params
            .into_iter()
            .find(|(k, _)| k == "name")
            .map(|(_, v)| v)
            .unwrap_or_default(),
        Some((code, _)) if code == "used_by_https" => "https".to_owned(),
        Some(_) => "push".to_owned(),
        None => coded.to_owned(),
    }
}

pub(in crate::secrets) async fn log(
    db: &Db,
    action: &str,
    id: i64,
    name: &str,
    extra: serde_json::Value,
) {
    let body = json!({"action": action, "id": id, "name": name, "detail": extra});
    // The log is a record, not part of the work: a failure here must not undo it.
    let _ = db
        .append(NewEvent::new("secret", "user", body.to_string()))
        .await;
}

impl Vault {
    /// Add a secret; returns its id.
    pub async fn add_secret(&self, db: &Db, new: NewSecret) -> Result<i64> {
        check_name(&new.name)?;
        check_value(&new.value)?;
        let (plain, meta) = match new.kind {
            Kind::ServiceKey => (new.value.clone(), "{}".to_owned()),
            Kind::CommandKey => {
                check_env(new.env_name.as_deref().unwrap_or_default())?;
                (new.value.clone(), "{}".to_owned())
            }
            structured => {
                let fields: Value = serde_json::from_str(&new.value)
                    .map_err(|_| Error::bad_secret("secret_fields_bad", &[]))?;
                let p = kinds::prepare(structured, &fields)?;
                (p.payload, p.meta)
            }
        };
        let key = self.master(db, true).await?;
        let (kind, name) = (new.kind, new.name.clone());
        let id = db
            .write(move |conn| {
                let tx = conn.transaction()?;
                let bots = serde_json::to_string(&new.bots)?;
                tx.execute(
                    "INSERT INTO secrets (kind, name, nonce, ciphertext, created_ms, updated_ms, env_name, hint, bots_json, meta_json)
                     VALUES (?1, ?2, x'', x'', ?3, ?3, ?4, ?5, ?6, ?7)",
                    params![kind.as_str(), new.name, now_ms(), new.env_name, new.hint, bots, meta],
                )
                .map_err(taken)?;
                let id = tx.last_insert_rowid();
                let (nonce, ct) = seal(&key, id, &plain)?;
                tx.execute(
                    "UPDATE secrets SET nonce = ?1, ciphertext = ?2 WHERE id = ?3",
                    params![nonce, ct, id],
                )?;
                tx.commit()?;
                Ok(id)
            })
            .await;
        self.forget_redactor().await;
        let id = id?;
        log(db, "add", id, &name, json!({"kind": kind.as_str()})).await;
        Ok(id)
    }

    /// Change a secret. Returns false if there is no such secret.
    pub async fn update_secret(&self, db: &Db, id: i64, mut patch: SecretPatch) -> Result<bool> {
        if let Some(n) = &patch.name {
            check_name(n)?;
        }
        if let Some(v) = &patch.value {
            check_value(v)?;
        }
        if let Some(e) = &patch.env_name {
            check_env(e)?;
        }
        let meta = self.merge_fields(db, id, &mut patch).await?;
        let key = self.master(db, patch.value.is_some()).await.ok();
        let sealed_with = if patch.value.is_some() {
            Some(key.ok_or_else(|| Error::master_key("master_key_no_edit", &[]))?)
        } else {
            None
        };
        let changed: Vec<&str> = [
            ("name", patch.name.is_some()),
            ("env_name", patch.env_name.is_some()),
            ("hint", patch.hint.is_some()),
            ("bots", patch.bots.is_some()),
            ("value", patch.value.is_some()),
        ]
        .into_iter()
        .filter_map(|(n, on)| on.then_some(n))
        .collect();
        let out = db
            .write(move |conn| apply_patch(conn, id, patch, meta.as_deref(), sealed_with.as_ref()))
            .await;
        self.forget_redactor().await;
        let name = out?;
        let Some(name) = name else {
            return Ok(false);
        };
        log(db, "update", id, &name, json!({"fields": changed})).await;
        Ok(true)
    }

    /// Delete a secret that nothing else holds.
    pub async fn delete_secret(&self, db: &Db, id: i64) -> Result<bool> {
        let Some(info) = self.secret_info(db, id).await? else {
            return Ok(false);
        };
        if !info.used_by.is_empty() {
            let used: Vec<String> = info.used_by.iter().map(|u| plain_use(u)).collect();
            return Err(Error::SecretInUse(anybot_core::coded(
                "secret_in_use",
                &[("name", &info.name), ("used", &used.join(", "))],
            )));
        }
        let n = db
            .write(move |c| Ok(c.execute("DELETE FROM secrets WHERE id = ?1", [id])?))
            .await?;
        self.forget_redactor().await;
        log(db, "delete", id, &info.name, json!({})).await;
        Ok(n > 0)
    }
}

fn apply_patch(
    conn: &mut rusqlite::Connection,
    id: i64,
    patch: SecretPatch,
    meta: Option<&str>,
    key: Option<&crate::secrets::Key>,
) -> Result<Option<String>> {
    let tx = conn.transaction()?;
    let current: Option<String> = tx
        .query_row("SELECT name FROM secrets WHERE id = ?1", [id], |r| r.get(0))
        .optional()?;
    let Some(old_name) = current else {
        return Ok(None);
    };
    let now = now_ms();
    if let Some(n) = &patch.name {
        tx.execute("UPDATE secrets SET name = ?1 WHERE id = ?2", params![n, id])
            .map_err(taken)?;
    }
    if let Some(e) = &patch.env_name {
        tx.execute(
            "UPDATE secrets SET env_name = ?1 WHERE id = ?2",
            params![e, id],
        )?;
    }
    if let Some(h) = &patch.hint {
        tx.execute("UPDATE secrets SET hint = ?1 WHERE id = ?2", params![h, id])?;
    }
    if let Some(b) = &patch.bots {
        let json = serde_json::to_string(b)?;
        tx.execute(
            "UPDATE secrets SET bots_json = ?1 WHERE id = ?2",
            params![json, id],
        )?;
    }
    if let (Some(v), Some(key)) = (&patch.value, key) {
        let (nonce, ct) = seal(key, id, v)?;
        tx.execute(
            "UPDATE secrets SET nonce = ?1, ciphertext = ?2 WHERE id = ?3",
            params![nonce, ct, id],
        )?;
    }
    if let Some(m) = meta {
        tx.execute(
            "UPDATE secrets SET meta_json = ?1 WHERE id = ?2",
            params![m, id],
        )?;
    }
    tx.execute(
        "UPDATE secrets SET updated_ms = ?1 WHERE id = ?2",
        params![now, id],
    )?;
    tx.commit()?;
    Ok(Some(patch.name.unwrap_or(old_name)))
}

#[cfg(test)]
#[path = "write_tests.rs"]
mod tests;
