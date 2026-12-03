//! Model services: where they are and which models they offered last time.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::json;

use crate::error::{Error, Result};
use crate::events::insert_in;
use crate::settings::now_ms;
use crate::{Db, NewEvent};

/// A model service as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provider {
    /// Row id.
    pub id: i64,
    /// Name shown to the user.
    pub name: String,
    /// `openai`, `anthropic` or `acp`.
    pub protocol: String,
    /// Address without the trailing path, e.g. `http://host:11434/v1`; empty
    /// for an external agent.
    pub base_url: String,
    /// `api` (an address) or `agent` (a program started on this computer).
    pub mode: String,
    /// Which external agent, e.g. `claude`; only in `agent` mode.
    pub agent_kind: Option<String>,
    /// The whole start command when the user changed it; `None` means the
    /// default of the kind.
    pub launch: Option<String>,
    /// What the last test of an external agent found: `ok`, `missing`,
    /// `login` or `error`.
    pub test_state: Option<String>,
    /// Why the last test failed, as shown to the user; `None` after a pass.
    pub test_message: Option<String>,
    /// Secret holding the key, if any.
    pub key_secret_id: Option<i64>,
    /// Model ids from the last successful test.
    pub models: Vec<String>,
    /// Result of the last test; `None` if never tested.
    pub last_test_ok: Option<bool>,
    /// Creation time, milliseconds since the Unix epoch.
    pub created_ms: i64,
    /// The subscription allowance last reported, keyed by limit kind; see
    /// [`Db::record_plan_usage`].
    pub plan: Option<serde_json::Value>,
}

/// Fields of a service about to be added or changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewProvider {
    /// Name shown to the user.
    pub name: String,
    /// `openai`, `anthropic` or `acp`.
    pub protocol: String,
    /// Address without the trailing path; empty for an external agent.
    pub base_url: String,
    /// `api` or `agent`.
    pub mode: String,
    /// Which external agent, in `agent` mode.
    pub agent_kind: Option<String>,
    /// A start command that replaces the default, in `agent` mode.
    pub launch: Option<String>,
}

impl NewProvider {
    /// A service reached at an address.
    pub fn api(
        name: impl Into<String>,
        protocol: impl Into<String>,
        base_url: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            protocol: protocol.into(),
            base_url: base_url.into(),
            mode: "api".into(),
            agent_kind: None,
            launch: None,
        }
    }
}

const COLUMNS: &str = "id, name, protocol, base_url, key_secret_id, models_json, last_test_ok, \
     created_ms, mode, agent_kind, launch, test_state, plan_json, test_message";

fn from_row(r: &Row<'_>) -> rusqlite::Result<Provider> {
    let models: String = r.get(5)?;
    Ok(Provider {
        id: r.get(0)?,
        name: r.get(1)?,
        protocol: r.get(2)?,
        base_url: r.get(3)?,
        key_secret_id: r.get(4)?,
        models: serde_json::from_str(&models).unwrap_or_default(),
        last_test_ok: r.get::<_, Option<i64>>(6)?.map(|v| v != 0),
        created_ms: r.get(7)?,
        mode: r.get(8)?,
        agent_kind: r.get(9)?,
        launch: r.get(10)?,
        test_state: r.get(11)?,
        plan: r
            .get::<_, Option<String>>(12)?
            .and_then(|t| serde_json::from_str(&t).ok()),
        test_message: r.get(13)?,
    })
}

fn log(conn: &mut Connection, kind: &str, id: i64, name: &str) -> Result<()> {
    let tx = conn.transaction()?;
    insert_in(
        &tx,
        &NewEvent::new(
            kind,
            "user",
            json!({ "provider_id": id, "name": name }).to_string(),
        ),
    )?;
    tx.commit()?;
    Ok(())
}

/// Delete (`keep` false) or archive (`keep` true) one service, unless a Bot
/// still uses it.
fn remove(conn: &mut Connection, id: i64, keep: bool) -> Result<bool> {
    let name: Option<String> = conn
        .query_row(
            "SELECT name FROM providers WHERE id = ?1 AND (?2 = 0 OR deleted_ms IS NULL)",
            params![id, keep],
            |r| r.get(0),
        )
        .optional()?;
    let Some(name) = name else {
        return Ok(false);
    };
    let mut users = conn.prepare(
        "SELECT DISTINCT b.name, b.deleted_ms IS NOT NULL FROM bot_models m
         JOIN bots b ON b.id = m.bot_id WHERE m.provider_id = ?1 ORDER BY b.name",
    )?;
    let names = users
        .query_map([id], |r| {
            let name: String = r.get(0)?;
            let gone: bool = r.get(1)?;
            Ok(if gone {
                format!("{name} (deleted)")
            } else {
                name
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(users);
    if !names.is_empty() {
        return Err(Error::ProviderInUse(names));
    }
    if keep {
        conn.execute(
            "UPDATE providers SET deleted_ms = ?2 WHERE id = ?1",
            params![id, now_ms()],
        )?;
        return log(conn, "provider.removed", id, &name).map(|()| true);
    }
    conn.execute(
        "DELETE FROM secrets WHERE id = (SELECT key_secret_id FROM providers WHERE id = ?1)",
        [id],
    )?;
    conn.execute("DELETE FROM providers WHERE id = ?1", [id])?;
    log(conn, "provider.removed", id, &name)?;
    Ok(true)
}

impl Db {
    /// All services, oldest first.
    pub async fn list_providers(&self) -> Result<Vec<Provider>> {
        self.read(|conn| {
            let mut stmt = conn.prepare_cached(&format!(
                "SELECT {COLUMNS} FROM providers WHERE deleted_ms IS NULL ORDER BY id"
            ))?;
            let rows = stmt.query_map([], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// One service.
    pub async fn get_provider(&self, id: i64) -> Result<Option<Provider>> {
        self.read(move |conn| {
            Ok(conn
                .query_row(
                    &format!(
                        "SELECT {COLUMNS} FROM providers WHERE id = ?1 AND deleted_ms IS NULL"
                    ),
                    [id],
                    from_row,
                )
                .optional()?)
        })
        .await
    }

    /// Add a service; returns it with its id.
    pub async fn add_provider(&self, p: NewProvider) -> Result<Provider> {
        self.write(move |conn| {
            conn.execute(
                "INSERT INTO providers (name, protocol, base_url, mode, agent_kind, launch, created_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    p.name,
                    p.protocol,
                    p.base_url,
                    p.mode,
                    p.agent_kind,
                    p.launch,
                    now_ms()
                ],
            )?;
            let id = conn.last_insert_rowid();
            log(conn, "provider.added", id, &p.name)?;
            Ok(conn.query_row(
                &format!("SELECT {COLUMNS} FROM providers WHERE id = ?1"),
                [id],
                from_row,
            )?)
        })
        .await
    }

    /// Change a service. A new address (or start command) clears the models
    /// and test result, since they belonged to the old one. Returns false if there is no such
    /// service.
    pub async fn update_provider(&self, id: i64, p: NewProvider) -> Result<bool> {
        self.write(move |conn| {
            let n = conn.execute(
                "UPDATE providers SET
                   models_json = CASE WHEN base_url = ?3 AND launch IS ?5 THEN models_json ELSE '[]' END,
                   test_state = CASE WHEN base_url = ?3 AND launch IS ?5 THEN test_state ELSE NULL END,
                   test_message = CASE WHEN base_url = ?3 AND launch IS ?5 THEN test_message ELSE NULL END,
                   last_test_ok = CASE WHEN base_url = ?3 AND launch IS ?5 THEN last_test_ok ELSE NULL END,
                   name = ?1, protocol = ?2, base_url = ?3, launch = ?5
                 WHERE id = ?4",
                params![p.name, p.protocol, p.base_url, id, p.launch],
            )?;
            if n > 0 {
                log(conn, "provider.changed", id, &p.name)?;
            }
            Ok(n > 0)
        })
        .await
    }

    /// Remove a service for good, with its key. Returns false if there is no
    /// such service.
    pub async fn delete_provider(&self, id: i64) -> Result<bool> {
        self.write(move |conn| remove(conn, id, false)).await
    }

    /// Hide a service but keep it and its key, so [`Db::restore_provider`] can
    /// bring it back. Refused while a Bot uses it; false if there is no such
    /// service.
    pub async fn archive_provider(&self, id: i64) -> Result<bool> {
        self.write(move |conn| remove(conn, id, true)).await
    }

    /// Bring an archived service back. False if there is none to restore.
    pub async fn restore_provider(&self, id: i64) -> Result<bool> {
        self.write(move |conn| {
            let name: Option<String> = conn
                .query_row(
                    "SELECT name FROM providers WHERE id = ?1 AND deleted_ms IS NOT NULL",
                    [id],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(name) = name else {
                return Ok(false);
            };
            conn.execute("UPDATE providers SET deleted_ms = NULL WHERE id = ?1", [id])?;
            log(conn, "provider.added", id, &name)?;
            Ok(true)
        })
        .await
    }

    /// Record a test of an external agent: its state, what it said when it
    /// failed and, when it works, its models.
    pub async fn record_agent_test(
        &self,
        id: i64,
        state: &str,
        message: Option<&str>,
        models: Option<Vec<String>>,
    ) -> Result<()> {
        let state = state.to_owned();
        let message = message.map(str::to_owned);
        self.write(move |conn| {
            let ok = models.is_some();
            let models = serde_json::to_string(&models.unwrap_or_default())?;
            conn.execute(
                "UPDATE providers SET test_state = ?1, last_test_ok = ?2, test_message = ?5,
                   models_json = CASE WHEN ?2 = 1 THEN ?3 ELSE models_json END WHERE id = ?4",
                params![state, i64::from(ok), models, id, message],
            )?;
            Ok(())
        })
        .await
    }

    /// Record a test: the models on success (`Some`), or the failure and
    /// what the service said.
    pub async fn record_provider_test(
        &self,
        id: i64,
        models: Option<Vec<String>>,
        message: Option<&str>,
    ) -> Result<()> {
        let message = message.map(str::to_owned);
        self.write(move |conn| {
            match models {
                Some(m) => conn.execute(
                    "UPDATE providers SET models_json = ?1, last_test_ok = 1, test_message = NULL
                     WHERE id = ?2",
                    params![serde_json::to_string(&m)?, id],
                )?,
                None => conn.execute(
                    "UPDATE providers SET last_test_ok = 0, test_message = ?2 WHERE id = ?1",
                    params![id, message],
                )?,
            };
            Ok(())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::NewProvider;
    use crate::test_support::temp_dir;
    use crate::{Db, MIGRATIONS};

    #[test]
    fn rebuild_keeps_services_and_bot_models() {
        let dir = temp_dir("agent_migration");
        let before = &MIGRATIONS[..13];
        Db::open_with(&dir, before).unwrap();
        let conn = Connection::open(dir.join("anybot.db")).unwrap();
        conn.execute_batch(
            "INSERT INTO providers (id, name, protocol, base_url, created_ms) VALUES (7, 'p', 'openai', 'http://x', 1);
             INSERT INTO bots (id, name, face_json, created_ms) VALUES (1, 'b', '{}', 1);
             INSERT INTO bot_models (bot_id, rank, provider_id, model) VALUES (1, 0, 7, 'm');",
        )
        .unwrap();
        drop(conn);
        Db::open(&dir).unwrap();
        let conn = Connection::open(dir.join("anybot.db")).unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        let row: (String, String, Option<String>) = conn
            .query_row(
                "SELECT protocol, mode, agent_kind FROM providers WHERE id = 7",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(row, ("openai".into(), "api".into(), None));
        let n: i64 = conn
            .query_row(
                "SELECT count(*) FROM bot_models WHERE provider_id = 7",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1);
        let bad: i64 = conn
            .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(bad, 0);
    }

    #[tokio::test]
    async fn agent_service_round_trips_and_launch_change_clears_the_test() {
        let db = Db::open(&temp_dir("agent_provider")).unwrap();
        let new = NewProvider {
            name: "Claude Code".into(),
            protocol: "acp".into(),
            base_url: String::new(),
            mode: "agent".into(),
            agent_kind: Some("claude".into()),
            launch: None,
        };
        let p = db.add_provider(new.clone()).await.unwrap();
        assert_eq!(
            (p.mode.as_str(), p.agent_kind.as_deref()),
            ("agent", Some("claude"))
        );
        db.record_provider_test(p.id, Some(vec!["default".into()]), None)
            .await
            .unwrap();
        assert!(db.update_provider(p.id, new.clone()).await.unwrap());
        let same = db.get_provider(p.id).await.unwrap().unwrap();
        assert_eq!((same.last_test_ok, same.models.len()), (Some(true), 1));
        let changed = NewProvider {
            launch: Some("my-agent --acp".into()),
            ..new
        };
        db.update_provider(p.id, changed).await.unwrap();
        let got = db.get_provider(p.id).await.unwrap().unwrap();
        assert_eq!(got.launch.as_deref(), Some("my-agent --acp"));
        assert_eq!((got.last_test_ok, got.models.len()), (None, 0));
    }

    #[tokio::test]
    async fn archived_service_hides_and_comes_back() {
        let db = Db::open(&temp_dir("provider_archive")).unwrap();
        let p = db
            .add_provider(NewProvider {
                name: "svc".into(),
                protocol: "openai".into(),
                base_url: "http://x".into(),
                mode: "api".into(),
                agent_kind: None,
                launch: None,
            })
            .await
            .unwrap();
        assert!(db.archive_provider(p.id).await.unwrap());
        assert!(db.get_provider(p.id).await.unwrap().is_none());
        assert!(db.list_providers().await.unwrap().is_empty());
        assert!(!db.archive_provider(p.id).await.unwrap());
        assert!(db.restore_provider(p.id).await.unwrap());
        assert_eq!(db.list_providers().await.unwrap().len(), 1);
        assert!(!db.restore_provider(p.id).await.unwrap());
        assert!(!db.restore_provider(999).await.unwrap());
    }
}
