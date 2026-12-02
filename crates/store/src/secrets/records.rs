//! Secrets as the 管理 page sees them: add, change, list (never the value), delete, and the audited use by a Bot.

use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use zeroize::Zeroize;

use super::checks::{check_env, check_name, check_value, taken};
use super::{Vault, kinds, open, seal};
use crate::error::{Error, Result};
use crate::settings::now_ms;
use crate::{Db, NewEvent};

/// What a secret is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A provider or MCP key; only AnyBot itself uses it.
    ServiceKey,
    /// Website login: sites, user name, password, optional two-step secret.
    Login,
    /// Payment card.
    Card,
    /// Contact details.
    Contact,
    /// A token a command may be given, such as `GITHUB_TOKEN`.
    CommandKey,
}

impl Kind {
    /// The name stored in the database and used by the API.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ServiceKey => "service_key",
            Self::Login => "login",
            Self::Card => "card",
            Self::Contact => "contact",
            Self::CommandKey => "command_key",
        }
    }

    /// The kind called `text`, if there is one.
    pub fn parse(text: &str) -> Option<Self> {
        [
            Self::ServiceKey,
            Self::Login,
            Self::Card,
            Self::Contact,
            Self::CommandKey,
        ]
        .into_iter()
        .find(|k| k.as_str() == text)
    }

    /// Whether the value is a set of fields (JSON) rather than one string.
    pub fn is_structured(self) -> bool {
        matches!(self, Self::Login | Self::Card | Self::Contact)
    }
}

/// A secret to add.
#[derive(Debug, Clone)]
pub struct NewSecret {
    /// What it is.
    pub kind: Kind,
    /// Shown in lists and used in `{{secret:name}}`.
    pub name: String,
    /// Environment variable of a command key.
    pub env_name: Option<String>,
    /// Text for the Bot, such as what it is for.
    pub hint: String,
    /// Bots that may use it (command keys only).
    pub bots: Vec<i64>,
    /// The value. Never stored or logged as is. For a login, card or contact
    /// it is the JSON text of its fields (see `kinds`).
    pub value: String,
}

/// Changes to a secret; `None` leaves a field alone.
#[derive(Debug, Clone, Default)]
pub struct SecretPatch {
    /// New name.
    pub name: Option<String>,
    /// New environment variable name (command keys).
    pub env_name: Option<String>,
    /// New hint.
    pub hint: Option<String>,
    /// New list of Bots that may use it.
    pub bots: Option<Vec<i64>>,
    /// New value (write-only). For a login, card or contact it is the JSON
    /// text of the fields to change; the others stay as they are.
    pub value: Option<String>,
}

/// When, by whom and for what a secret was last used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastUse {
    /// Milliseconds since the Unix epoch.
    pub at_ms: i64,
    /// Bot name, or who else used it.
    pub by: String,
    /// What it was used for.
    pub purpose: String,
}

/// A secret without its value.
#[derive(Debug, Clone)]
pub struct SecretInfo {
    /// Row id.
    pub id: i64,
    /// Kind, as in [`Kind::as_str`].
    pub kind: String,
    /// Name.
    pub name: String,
    /// Environment variable of a command key.
    pub env_name: Option<String>,
    /// Hint for the Bot.
    pub hint: String,
    /// The fields a list may show: sites and user name of a login, brand,
    /// last four digits and expiry of a card. Never a value.
    pub meta: Value,
    /// Bots that may use it.
    pub bots: Vec<i64>,
    /// Creation time.
    pub created_ms: i64,
    /// Last change.
    pub updated_ms: i64,
    /// Last use, if any.
    pub last_used: Option<LastUse>,
    /// What holds this secret (service names, HTTPS, push). Not empty means
    /// it cannot be deleted here.
    pub used_by: Vec<String>,
}

/// One use of a secret by a Bot, for the activity log.
#[derive(Debug, Clone, Copy)]
pub struct Use<'a> {
    /// The Bot using it.
    pub bot_id: i64,
    /// What for, e.g. the command line with placeholders still in it.
    pub purpose: &'a str,
    /// Who approved it, e.g. `user` or `規則`.
    pub approved_by: &'a str,
}

/// `(id, kind, name, nonce, ciphertext)` of a stored secret.
type Sealed = (i64, String, String, Vec<u8>, Vec<u8>);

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

pub(super) async fn log(db: &Db, action: &str, id: i64, name: &str, extra: serde_json::Value) {
    let body = json!({"action": action, "id": id, "name": name, "detail": extra});
    // The log is a record, not part of the work: a failure here must not undo it.
    let _ = db
        .append(NewEvent::new("secret", "user", body.to_string()))
        .await;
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
            .write(move |conn| apply_patch(conn, id, patch, meta, sealed_with.as_ref()))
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

    /// Open a command key for a Bot: checks the kind and that the Bot is
    /// allowed, records the use (last-used column and an activity event) and
    /// returns the value for the one command about to run.
    pub async fn reveal_for_bot(&self, db: &Db, id: i64, using: Use<'_>) -> Result<String> {
        let info = self
            .secret_info(db, id)
            .await?
            .ok_or(Error::NoSuchSecret(id))?;
        if info.kind != Kind::CommandKey.as_str() || !info.bots.contains(&using.bot_id) {
            return Err(Error::bad_secret(
                "secret_not_allowed",
                &[("name", &info.name)],
            ));
        }
        let value = self
            .reveal_for_request(db, id)
            .await?
            .ok_or(Error::NoSuchSecret(id))?;
        let (bot, purpose) = (using.bot_id, using.purpose.to_owned());
        db.write(move |c| {
            let by: String = c
                .query_row("SELECT name FROM bots WHERE id = ?1", [bot], |r| r.get(0))
                .optional()?
                .unwrap_or_else(|| format!("Bot {bot}"));
            c.execute(
                "UPDATE secrets SET last_used_ms = ?1, last_used_by = ?2, last_used_for = ?3 WHERE id = ?4",
                params![now_ms(), by, purpose, id],
            )?;
            Ok(())
        })
        .await?;
        let mut ev = NewEvent::new(
            "secret",
            "bot",
            json!({"action": "use", "id": id, "name": info.name, "purpose": using.purpose, "approved_by": using.approved_by})
                .to_string(),
        );
        ev.bot_id = Some(using.bot_id);
        db.append(ev).await?;
        Ok(value)
    }

    /// Every `(name, value)`, opened. For the output filter only. A login,
    /// card or contact gives one pair per sensitive field.
    pub(super) async fn all_plain(&self, db: &Db) -> Result<Vec<(String, String)>> {
        let rows: Vec<Sealed> = db
            .read(|c| {
                let mut st = c.prepare("SELECT id, kind, name, nonce, ciphertext FROM secrets")?;
                let rows = st.query_map([], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
                })?;
                Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
            })
            .await?;
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let key = self.master(db, false).await?;
        let mut out = Vec::new();
        for (id, kind, name, nonce, ct) in rows {
            let mut plain = open(&key, id, &nonce, &ct)?;
            if Kind::parse(&kind).is_some_and(Kind::is_structured) {
                out.extend(
                    kinds::sensitive(&kind, &plain)
                        .into_iter()
                        .map(|v| (name.clone(), v)),
                );
                plain.zeroize();
            } else {
                out.push((name, plain));
            }
        }
        Ok(out)
    }
}

fn apply_patch(
    conn: &mut rusqlite::Connection,
    id: i64,
    patch: SecretPatch,
    meta: Option<String>,
    key: Option<&super::Key>,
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
    if let Some(m) = &meta {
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
