//! Settings stored in the database, read through three layers.

#[cfg(test)]
mod tests;

use std::time::{SystemTime, UNIX_EPOCH};

use anybot_core::{Scope, SettingDef, SettingError};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::events::insert_in;
use crate::{Db, NewEvent};

/// Event kind logged for every settings change.
pub const CHANGED: &str = "setting.changed";

/// Whose value a write or reset is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The system-wide value.
    System,
    /// The default shared by all bots.
    Default,
    /// One bot.
    Bot(i64),
    /// One device.
    Device(String),
}

/// Who is asking, for reading a setting.
#[derive(Debug, Clone, Default)]
pub struct ViewCtx {
    /// The bot, for bot-scoped settings.
    pub bot: Option<i64>,
    /// The device, for device-scoped settings.
    pub device: Option<String>,
}

/// Which layer a value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The bot's own value.
    Bot,
    /// The default for all bots.
    Default,
    /// The device's own value.
    Device,
    /// The system value.
    System,
    /// Nothing stored; the built-in default.
    Builtin,
}

impl Target {
    pub(crate) fn parts(&self) -> (&'static str, String) {
        match self {
            Self::System => ("system", String::new()),
            Self::Default => ("default", String::new()),
            Self::Bot(id) => ("bot", id.to_string()),
            Self::Device(id) => ("device", id.clone()),
        }
    }

    fn allowed_for(&self, scope: Scope) -> bool {
        matches!(
            (scope, self),
            (Scope::System, Self::System)
                | (Scope::Bot, Self::Default | Self::Bot(_))
                | (Scope::Device, Self::System | Self::Device(_))
        )
    }
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

pub(crate) fn def_for(key: &str) -> Result<&'static SettingDef> {
    anybot_core::find(key).ok_or_else(|| SettingError::UnknownKey(key.to_owned()).into())
}

/// Refuse bad values and targets before anything is written.
pub(crate) fn check_write(key: &str, target: &Target, value: Option<&Value>) -> Result<()> {
    let def = def_for(key)?;
    if !target.allowed_for(def.scope) {
        return Err(Error::BadTarget(key.to_owned()));
    }
    if let Some(v) = value {
        def.check(v)?;
    }
    Ok(())
}

pub(crate) fn read_row(conn: &Connection, key: &str, target: &Target) -> Result<Option<Value>> {
    let (scope, owner) = target.parts();
    let text: Option<String> = conn
        .query_row(
            "SELECT value_json FROM settings WHERE scope = ?1 AND owner = ?2 AND key = ?3",
            params![scope, owner, key],
            |r| r.get(0),
        )
        .optional()?;
    Ok(text.map(|t| serde_json::from_str(&t)).transpose()?)
}

pub(crate) fn upsert_row(
    conn: &Connection,
    key: &str,
    target: &Target,
    value: &Value,
) -> Result<()> {
    let (scope, owner) = target.parts();
    conn.execute(
        "INSERT INTO settings (scope, owner, key, value_json, updated_ms) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (scope, owner, key) DO UPDATE SET value_json = ?4, updated_ms = ?5",
        params![scope, owner, key, serde_json::to_string(value)?, now_ms()],
    )?;
    Ok(())
}

fn layers(def: &SettingDef, ctx: &ViewCtx) -> Vec<(Target, Source)> {
    let mut v = Vec::new();
    match def.scope {
        Scope::Bot => {
            if let Some(id) = ctx.bot {
                v.push((Target::Bot(id), Source::Bot));
            }
            v.push((Target::Default, Source::Default));
        }
        Scope::Device => {
            if let Some(id) = &ctx.device {
                v.push((Target::Device(id.clone()), Source::Device));
            }
            v.push((Target::System, Source::System));
        }
        Scope::System => v.push((Target::System, Source::System)),
    }
    v
}

impl Db {
    /// The value of `key` as seen by `ctx`, and the layer it came from.
    pub async fn get_setting(&self, key: &str, ctx: ViewCtx) -> Result<(Value, Source)> {
        let def = def_for(key)?;
        let key = key.to_owned();
        self.read(move |conn| {
            for (target, source) in layers(def, &ctx) {
                if let Some(v) = read_row(conn, &key, &target)? {
                    return Ok((v, source));
                }
            }
            Ok((def.default_value(), Source::Builtin))
        })
        .await
    }

    /// Validate and store a value, logging a `setting.changed` event in the
    /// same transaction. Nothing is written if it is refused. Returns the
    /// seq of the event.
    pub async fn set_setting(
        &self,
        key: &str,
        target: Target,
        value: Value,
        actor: &str,
    ) -> Result<u64> {
        check_write(key, &target, Some(&value))?;
        let seq = self.change(key, target, Some(value), actor).await?;
        seq.ok_or(Error::WriterGone)
    }

    /// Remove a stored value so the next layer shows through. Returns the
    /// event seq, or `None` if there was nothing to remove.
    pub async fn reset_setting(
        &self,
        key: &str,
        target: Target,
        actor: &str,
    ) -> Result<Option<u64>> {
        check_write(key, &target, None)?;
        self.change(key, target, None, actor).await
    }

    /// Put back the value a logged change replaced. This is itself logged.
    pub async fn revert_setting(&self, seq: u64, actor: &str) -> Result<Option<u64>> {
        let found = self.read_since(seq.saturating_sub(1), 1).await?;
        let ev = found
            .into_iter()
            .find(|e| e.seq == seq && e.data.kind == CHANGED)
            .ok_or(Error::NoSuchChange(seq))?;
        let body: Value = serde_json::from_str(&ev.data.body)?;
        let text = |k: &str| body.get(k).and_then(Value::as_str).map(str::to_owned);
        let (key, scope) = (text("key").ok_or(Error::NoSuchChange(seq))?, text("scope"));
        let owner = text("owner").unwrap_or_default();
        let target = match scope.as_deref() {
            Some("system") => Target::System,
            Some("default") => Target::Default,
            Some("bot") => Target::Bot(owner.parse().map_err(|_| Error::NoSuchChange(seq))?),
            Some("device") => Target::Device(owner),
            _ => return Err(Error::NoSuchChange(seq)),
        };
        match body.get("before").filter(|v| !v.is_null()) {
            Some(v) => self
                .set_setting(&key, target, v.clone(), actor)
                .await
                .map(Some),
            None => self.reset_setting(&key, target, actor).await,
        }
    }

    async fn change(
        &self,
        key: &str,
        target: Target,
        after: Option<Value>,
        actor: &str,
    ) -> Result<Option<u64>> {
        let (key, actor) = (key.to_owned(), actor.to_owned());
        let notify = self.inner.notify.clone();
        self.write(move |conn| {
            let tx = conn.transaction()?;
            let before = read_row(&tx, &key, &target)?;
            match &after {
                Some(v) => upsert_row(&tx, &key, &target, v)?,
                None if before.is_none() => return Ok(None),
                None => {
                    let (scope, owner) = target.parts();
                    tx.execute(
                        "DELETE FROM settings WHERE scope = ?1 AND owner = ?2 AND key = ?3",
                        params![scope, owner, key],
                    )?;
                }
            }
            let (scope, owner) = target.parts();
            let body = serde_json::json!({
                "key": key, "scope": scope, "owner": owner,
                "before": before, "after": after,
            });
            let mut event = NewEvent::new(CHANGED, actor, body.to_string());
            if let Target::Bot(id) = &target {
                event.bot_id = Some(*id);
            }
            let (seq, _) = insert_in(&tx, &event)?;
            tx.commit()?;
            let _ = notify.send(seq);
            Ok(Some(seq))
        })
        .await
    }
}
