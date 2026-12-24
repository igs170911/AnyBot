//! The external MCP servers the person connected and which Bots may use them.

use rusqlite::{OptionalExtension, Row, params};
use serde_json::{Map, Value};

use crate::Db;
use crate::error::{Error, Result};
use crate::settings::now_ms;

/// One connected MCP server.
#[derive(Debug, Clone, PartialEq)]
pub struct McpRow {
    /// Row id.
    pub id: i64,
    /// Name; part of every tool name (`mcp__<name>__<tool>`).
    pub name: String,
    /// `stdio` (a child process) or `http` (streamable HTTP).
    pub transport: String,
    /// The program of a `stdio` server.
    pub command: String,
    /// Its arguments, one entry each (no shell).
    pub args: Vec<String>,
    /// Environment of the child: values are text or `{"secret": id}`.
    pub env: Value,
    /// The address of an `http` server.
    pub url: String,
    /// Headers sent to it: values are text or `{"secret": id}`.
    pub headers: Value,
    /// Off means no Bot is offered its tools.
    pub enabled: bool,
    /// When it was added.
    pub created_ms: i64,
    /// The vault secret with the tokens of its sign-in, when the person signed in.
    pub sign_in: Option<i64>,
}

/// A server to add.
#[derive(Debug, Clone, PartialEq)]
pub struct NewMcp {
    /// Name.
    pub name: String,
    /// `stdio` or `http`.
    pub transport: String,
    /// Program of a `stdio` server.
    pub command: String,
    /// Its arguments.
    pub args: Vec<String>,
    /// Environment (an object).
    pub env: Value,
    /// Address of an `http` server.
    pub url: String,
    /// Headers (an object).
    pub headers: Value,
    /// Whether Bots may use it.
    pub enabled: bool,
}

/// What to change; `None` keeps the stored value.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct McpPatch {
    /// New name.
    pub name: Option<String>,
    /// New transport.
    pub transport: Option<String>,
    /// New program.
    pub command: Option<String>,
    /// New arguments.
    pub args: Option<Vec<String>>,
    /// New environment.
    pub env: Option<Value>,
    /// New address.
    pub url: Option<String>,
    /// New headers.
    pub headers: Option<Value>,
    /// On or off.
    pub enabled: Option<bool>,
}

const COLUMNS: &str = "id, name, transport, command, args_json, env_json, url, headers_json, enabled, created_ms, sign_in_secret";

fn object(text: &str) -> Value {
    serde_json::from_str::<Value>(text)
        .ok()
        .filter(Value::is_object)
        .unwrap_or_else(|| Value::Object(Map::new()))
}

fn from_row(r: &Row<'_>) -> rusqlite::Result<McpRow> {
    let args: String = r.get(4)?;
    let env: String = r.get(5)?;
    let headers: String = r.get(7)?;
    Ok(McpRow {
        id: r.get(0)?,
        name: r.get(1)?,
        transport: r.get(2)?,
        command: r.get(3)?,
        args: serde_json::from_str(&args).unwrap_or_default(),
        env: object(&env),
        url: r.get(6)?,
        headers: object(&headers),
        enabled: r.get::<_, i64>(8)? != 0,
        created_ms: r.get(9)?,
        sign_in: r.get(10)?,
    })
}

fn taken(e: rusqlite::Error, name: &str) -> Error {
    match e {
        rusqlite::Error::SqliteFailure(f, _)
            if f.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            Error::McpNameTaken(name.to_owned())
        }
        other => Error::Sqlite(other),
    }
}

/// Delete the tokens of a server's sign-in.
fn forget_sign_in(c: &rusqlite::Connection, id: i64) -> Result<()> {
    c.execute(
        "DELETE FROM secrets WHERE id = (SELECT sign_in_secret FROM mcp_servers WHERE id = ?1)",
        [id],
    )?;
    c.execute(
        "UPDATE mcp_servers SET sign_in_secret = NULL WHERE id = ?1",
        [id],
    )?;
    Ok(())
}

impl Db {
    /// Every server, oldest first.
    pub async fn list_mcp_servers(&self) -> Result<Vec<McpRow>> {
        self.read(|c| {
            let mut st = c.prepare(&format!("SELECT {COLUMNS} FROM mcp_servers ORDER BY id"))?;
            let rows = st.query_map([], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// One server.
    pub async fn get_mcp_server(&self, id: i64) -> Result<Option<McpRow>> {
        self.read(move |c| {
            let sql = format!("SELECT {COLUMNS} FROM mcp_servers WHERE id = ?1");
            Ok(c.query_row(&sql, [id], from_row).optional()?)
        })
        .await
    }

    /// Add a server; a name already taken is [`Error::McpNameTaken`].
    pub async fn add_mcp_server(&self, new: NewMcp) -> Result<McpRow> {
        self.write(move |c| {
            c.execute(
                "INSERT INTO mcp_servers (name, transport, command, args_json, env_json, url, headers_json, enabled, created_ms) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    new.name,
                    new.transport,
                    new.command,
                    serde_json::to_string(&new.args)?,
                    new.env.to_string(),
                    new.url,
                    new.headers.to_string(),
                    i64::from(new.enabled),
                    now_ms()
                ],
            )
            .map_err(|e| taken(e, &new.name))?;
            let id = c.last_insert_rowid();
            let sql = format!("SELECT {COLUMNS} FROM mcp_servers WHERE id = ?1");
            Ok(c.query_row(&sql, [id], from_row)?)
        })
        .await
    }

    /// Change a server; `false` when there is none with this id.
    pub async fn update_mcp_server(&self, id: i64, patch: McpPatch) -> Result<bool> {
        self.write(move |c| {
            let sql = format!("SELECT {COLUMNS} FROM mcp_servers WHERE id = ?1");
            let Some(mut row) = c.query_row(&sql, [id], from_row).optional()? else {
                return Ok(false);
            };
            if let Some(v) = patch.name {
                row.name = v;
            }
            if let Some(v) = patch.transport {
                row.transport = v;
            }
            if let Some(v) = patch.command {
                row.command = v;
            }
            if let Some(v) = patch.args {
                row.args = v;
            }
            if let Some(v) = patch.env {
                row.env = v;
            }
            if let Some(v) = patch.url.filter(|v| *v != row.url) {
                row.url = v;
                // the tokens were given for the old address: never send them to another one
                forget_sign_in(c, id)?;
            }
            if let Some(v) = patch.headers {
                row.headers = v;
            }
            if let Some(v) = patch.enabled {
                row.enabled = v;
            }
            c.execute(
                "UPDATE mcp_servers SET name = ?2, transport = ?3, command = ?4, args_json = ?5, env_json = ?6, \
                 url = ?7, headers_json = ?8, enabled = ?9 WHERE id = ?1",
                params![
                    id,
                    row.name,
                    row.transport,
                    row.command,
                    serde_json::to_string(&row.args)?,
                    row.env.to_string(),
                    row.url,
                    row.headers.to_string(),
                    i64::from(row.enabled)
                ],
            )
            .map_err(|e| taken(e, &row.name))?;
            Ok(true)
        })
        .await
    }

    /// Delete a server and its Bot links; `false` when there is none.
    pub async fn delete_mcp_server(&self, id: i64) -> Result<bool> {
        self.write(move |c| {
            c.execute("DELETE FROM mcp_bots WHERE server_id = ?1", [id])?;
            forget_sign_in(c, id)?;
            Ok(c.execute("DELETE FROM mcp_servers WHERE id = ?1", [id])? > 0)
        })
        .await
    }

    /// The Bots that use this server.
    pub async fn mcp_server_bots(&self, id: i64) -> Result<Vec<i64>> {
        self.read(move |c| {
            let mut st =
                c.prepare("SELECT bot_id FROM mcp_bots WHERE server_id = ?1 ORDER BY bot_id")?;
            let rows = st.query_map([id], |r| r.get(0))?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Every (server id, Bot id) link.
    pub async fn mcp_links(&self) -> Result<Vec<(i64, i64)>> {
        self.read(|c| {
            let mut st =
                c.prepare("SELECT server_id, bot_id FROM mcp_bots ORDER BY server_id, bot_id")?;
            let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Replace the Bots that use a server; `false` when the server does not exist.
    pub async fn set_mcp_server_bots(&self, id: i64, bots: Vec<i64>) -> Result<bool> {
        self.write(move |c| {
            let exists: Option<i64> = c
                .query_row("SELECT id FROM mcp_servers WHERE id = ?1", [id], |r| {
                    r.get(0)
                })
                .optional()?;
            if exists.is_none() {
                return Ok(false);
            }
            c.execute("DELETE FROM mcp_bots WHERE server_id = ?1", [id])?;
            for bot in bots {
                c.execute(
                    "INSERT OR IGNORE INTO mcp_bots (server_id, bot_id) VALUES (?1, ?2)",
                    params![id, bot],
                )?;
            }
            Ok(true)
        })
        .await
    }

    /// The enabled servers this Bot uses.
    pub async fn mcp_servers_for_bot(&self, bot_id: i64) -> Result<Vec<McpRow>> {
        self.read(move |c| {
            let sql = format!(
                "SELECT {COLUMNS} FROM mcp_servers WHERE enabled = 1 \
                 AND id IN (SELECT server_id FROM mcp_bots WHERE bot_id = ?1) ORDER BY id"
            );
            let mut st = c.prepare(&sql)?;
            let rows = st.query_map([bot_id], from_row)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }
}

#[cfg(test)]
#[path = "mcp_tests.rs"]
mod tests;
