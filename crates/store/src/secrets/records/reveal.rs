//! Opening secrets: for one command of a Bot (audited) and for the output filter.

use rusqlite::{OptionalExtension, params};
use serde_json::json;
use zeroize::Zeroize;

use super::{Kind, Use};
use crate::error::{Error, Result};
use crate::secrets::{Vault, kinds, open, sign_in};
use crate::settings::now_ms;
use crate::{Db, NewEvent};

/// `(id, kind, name, nonce, ciphertext)` of a stored secret.
type Sealed = (i64, String, String, Vec<u8>, Vec<u8>);

impl Vault {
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
        self.record_use(db, id, &info.name, using).await?;
        Ok(value)
    }

    /// Write down one use of secret `id` by a Bot: the last-used columns and an activity event (never the value).
    pub(in crate::secrets) async fn record_use(
        &self,
        db: &Db,
        id: i64,
        name: &str,
        using: Use<'_>,
    ) -> Result<()> {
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
            json!({"action": "use", "id": id, "name": name, "purpose": using.purpose, "approved_by": using.approved_by})
                .to_string(),
        );
        ev.bot_id = Some(using.bot_id);
        db.append(ev).await?;
        Ok(())
    }

    /// Every `(name, value)`, opened. For the output filter only. A login,
    /// card or contact gives one pair per sensitive field.
    pub(in crate::secrets) async fn all_plain(&self, db: &Db) -> Result<Vec<(String, String)>> {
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
                out.extend(sign_in::tokens(&plain).map(|t| (name.clone(), t)));
                out.push((name, plain));
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "reveal_tests.rs"]
mod tests;
