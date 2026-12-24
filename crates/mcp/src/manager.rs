//! All the MCP servers: which connection belongs to which server, and the tools of them a Bot is offered.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anybot_store::{Db, McpRow};
use anybot_tools::{BoxFuture, PermitCheck, Tool, ToolSource};

use crate::error::Result;
use crate::secrets::Secrets;
use crate::sign_in::SignIns;
use crate::slot::{Slot, Status};

pub use crate::slot::Page;

/// The pause after a first failure before the next try; it doubles each time up to a minute.
const FIRST_PAUSE: Duration = Duration::from_secs(2);

/// A tool of a server, as the page that tests the connection shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// The name a Bot calls it by (`mcp__<server>__<tool>`).
    pub name: String,
    /// What the server says it is for.
    pub description: String,
    /// The server says it only reads (`readOnlyHint`).
    pub read_only: bool,
}

/// The MCP servers a person connected.
#[derive(Clone)]
pub struct Mcp {
    slots: Arc<Mutex<HashMap<i64, Arc<Slot>>>>,
    secrets: Arc<dyn Secrets>,
    check: Arc<dyn PermitCheck>,
    pause: Duration,
    sign_ins: SignIns,
}

impl std::fmt::Debug for Mcp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let n = self.slots().len();
        f.debug_struct("Mcp").field("servers", &n).finish()
    }
}

impl Mcp {
    /// No server is connected until a Bot needs it. `secrets` opens the secrets of a setup and `check` is the
    /// gate's permit check every tool runs behind.
    pub fn new(secrets: Arc<dyn Secrets>, check: Arc<dyn PermitCheck>) -> Self {
        Self {
            slots: Arc::default(),
            secrets,
            check,
            pause: FIRST_PAUSE,
            sign_ins: SignIns::default(),
        }
    }

    /// The pause after a first failed connection (tests make it short).
    #[must_use]
    pub fn with_pause(mut self, pause: Duration) -> Self {
        self.pause = pause;
        self
    }

    /// The sign-ins on their way.
    pub fn sign_ins(&self) -> &SignIns {
        &self.sign_ins
    }

    fn slots(&self) -> std::sync::MutexGuard<'_, HashMap<i64, Arc<Slot>>> {
        self.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The slot of this setup; a changed setup gets a new one and the old connection ends.
    fn slot_for(&self, row: &McpRow) -> Arc<Slot> {
        let mut slots = self.slots();
        if let Some(slot) = slots.get(&row.id).filter(|s| s.row == *row) {
            return slot.clone();
        }
        let slot = Slot::new(
            row.clone(),
            self.secrets.clone(),
            self.check.clone(),
            self.pause,
        );
        if let Some(old) = slots.insert(row.id, slot.clone()) {
            tokio::spawn(async move { old.close().await });
        }
        slot
    }

    /// The server was changed, switched off or deleted: end its connection.
    pub async fn forget(&self, id: i64) {
        let old = self.slots().remove(&id);
        if let Some(old) = old {
            old.close().await;
        }
    }

    /// How the server is doing; a server nobody has needed yet is not connected and has no failure.
    pub async fn status(&self, id: i64) -> Status {
        let slot = self.slots().get(&id).cloned();
        match slot {
            Some(slot) => slot.status().await,
            None => Status {
                connected: false,
                failure: None,
                tools: 0,
            },
        }
    }

    /// Connect now with a fresh connection and say what the server offers.
    pub async fn test(&self, db: &Db, row: &McpRow) -> Result<Vec<Offered>> {
        let tools = self.slot_for(row).test(db).await?;
        Ok(tools
            .iter()
            .map(|t| Offered {
                name: t.name().to_owned(),
                description: t.description().to_owned(),
                read_only: t.kind() == Some("read"),
            })
            .collect())
    }
}

/// What a screen of an MCP App asks of its server.
impl Mcp {
    /// The page at `uri` (a `ui://` address) of this server, read once per setup.
    pub async fn page(&self, db: &Db, row: &McpRow, uri: &str) -> Result<Page> {
        if !uri.starts_with("ui://") {
            return Err(crate::Error::BadUri(uri.to_owned()));
        }
        self.slot_for(row).page(db, uri).await
    }

    /// `resources/read` on this server for a screen (any address the server knows).
    pub async fn read(&self, db: &Db, row: &McpRow, uri: &str) -> Result<serde_json::Value> {
        self.slot_for(row).read(db, uri).await
    }

    /// The `tools/list` entry of the tool the server calls `tool`, as the server sent it.
    pub async fn tool_entry(
        &self,
        db: &Db,
        row: &McpRow,
        tool: &str,
    ) -> Result<Option<serde_json::Value>> {
        Ok(self.slot_for(row).remote(db, tool).await?.map(|r| r.def))
    }

    /// A screen calls `tool` of this server with `args`; the answer is the `tools/call` result as JSON.
    /// Refused for a tool a screen may not call, and for one that changes things until `confirmed`.
    pub async fn app_call(
        &self,
        db: &Db,
        row: &McpRow,
        tool: &str,
        args: serde_json::Value,
        confirmed: bool,
    ) -> Result<serde_json::Value> {
        self.slot_for(row).app_call(db, tool, args, confirmed).await
    }
}

impl ToolSource for Mcp {
    fn tools_for<'a>(&'a self, db: &'a Db, bot_id: i64) -> BoxFuture<'a, Vec<Arc<dyn Tool>>> {
        Box::pin(async move {
            let rows = db.mcp_servers_for_bot(bot_id).await.unwrap_or_default();
            let mut jobs = tokio::task::JoinSet::new();
            for (n, row) in rows.iter().enumerate() {
                let (slot, db) = (self.slot_for(row), db.clone());
                jobs.spawn(async move { (n, slot.tools(&db).await) });
            }
            let mut found = Vec::new();
            while let Some(done) = jobs.join_next().await {
                found.extend(done);
            }
            found.sort_by_key(|(n, _)| *n);
            found.into_iter().flat_map(|(_, tools)| tools).collect()
        })
    }

    fn find(&self, name: &str) -> Option<Arc<dyn Tool>> {
        let slots: Vec<Arc<Slot>> = self.slots().values().cloned().collect();
        slots
            .iter()
            .flat_map(|s| s.cached())
            .find(|t| t.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use anybot_tools::test_support::AcceptAll;
    use serde_json::json;

    use super::*;

    struct NoSecrets;

    impl Secrets for NoSecrets {
        fn reveal<'a>(&'a self, _db: &'a Db, _id: i64) -> BoxFuture<'a, Option<String>> {
            Box::pin(async { None })
        }
    }

    fn row(id: i64, command: &str) -> McpRow {
        McpRow {
            id,
            name: "s".into(),
            transport: "stdio".into(),
            command: command.into(),
            args: Vec::new(),
            env: json!({}),
            url: String::new(),
            headers: json!({}),
            enabled: true,
            created_ms: 0,
            sign_in: None,
        }
    }

    fn mcp() -> Mcp {
        Mcp::new(Arc::new(NoSecrets), Arc::new(AcceptAll))
    }

    #[tokio::test]
    async fn a_server_nobody_needed_yet_is_not_connected_and_has_no_failure() {
        let st = mcp().status(5).await;
        assert!(!st.connected && st.failure.is_none() && st.tools == 0);
    }

    #[tokio::test]
    async fn the_same_setup_keeps_its_slot_and_a_changed_one_gets_a_new_slot() {
        let m = mcp();
        let a = m.slot_for(&row(1, "x"));
        assert!(Arc::ptr_eq(&a, &m.slot_for(&row(1, "x"))));
        let b = m.slot_for(&row(1, "y"));
        assert!(!Arc::ptr_eq(&a, &b));
        m.forget(1).await;
        assert!(m.find("mcp__s__t").is_none());
    }
}
