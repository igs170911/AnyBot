//! The connection to one MCP server: made when it is first needed, made again after it failed (with a pause
//! that grows), and its list of tools kept until the server says it changed.

use std::collections::HashMap;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anybot_store::{Db, McpRow};
use anybot_tools::{PermitCheck, Tool, guarded};
use rmcp::handler::client::ClientHandler;
use rmcp::service::{NotificationContext, RunningService};
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::transport::{StreamableHttpClientTransport, TokioChildProcess};
use rmcp::{RoleClient, ServiceExt};
use serde_json::{Value, json};

mod screen;

pub use screen::Page;

use crate::error::{Error, Result};
use crate::name::tool_name;
use crate::secrets::{Secrets, resolve};
use crate::tool::{McpTool, Remote};

/// How long a server may take to start and answer the first questions.
const CONNECT: Duration = Duration::from_secs(20);
/// How long one tool call may take.
const CALL: Duration = Duration::from_secs(300);
/// The pause after a failure never grows past this.
const MAX_PAUSE: Duration = Duration::from_secs(60);

/// Notes when the server says its tools changed.
#[derive(Clone)]
struct Watcher(Arc<AtomicBool>);

impl ClientHandler for Watcher {
    /// What this client says about itself in `initialize`: it can show the screens of MCP Apps.
    fn get_info(&self) -> rmcp::model::ClientConfig {
        let mut info = rmcp::model::ClientConfig::default();
        let mut ui = serde_json::Map::new();
        ui.insert("mimeTypes".into(), json!([crate::app::MIME]));
        let mut extensions = rmcp::model::ExtensionCapabilities::new();
        extensions.insert(crate::app::EXTENSION.to_owned(), ui);
        info.capabilities.extensions = Some(extensions);
        info
    }

    async fn on_tool_list_changed(&self, _context: NotificationContext<RoleClient>) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// A live connection.
struct Conn {
    service: RunningService<RoleClient, Watcher>,
    /// Set when the server announced a new list of tools.
    changed: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    conn: Option<Arc<Conn>>,
    failures: u32,
    retry_at: Option<Instant>,
    failure: Option<Error>,
}

/// How a server is doing, for the page that lists them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    /// A connection is up.
    pub connected: bool,
    /// Why the last attempt failed, until one works.
    pub failure: Option<Error>,
    /// How many tools the server offered at the last look.
    pub tools: usize,
}

/// One server: its setup as it was when this slot was made, and its connection.
pub(crate) struct Slot {
    pub row: McpRow,
    secrets: Arc<dyn Secrets>,
    check: Arc<dyn PermitCheck>,
    pause: Duration,
    state: tokio::sync::Mutex<State>,
    tools: Mutex<Vec<Arc<dyn Tool>>>,
    /// Every tool the server listed, those only a screen may call too.
    remotes: Mutex<Vec<Remote>>,
    /// The screens read so far, by `ui://` address (a changed setup gets a new slot, so they go with it).
    pages: Mutex<HashMap<String, Page>>,
}

fn connect_error(e: impl std::fmt::Display) -> Error {
    Error::Connect(e.to_string())
}

impl Slot {
    pub(crate) fn new(
        row: McpRow,
        secrets: Arc<dyn Secrets>,
        check: Arc<dyn PermitCheck>,
        pause: Duration,
    ) -> Arc<Self> {
        Arc::new(Self {
            row,
            secrets,
            check,
            pause,
            state: tokio::sync::Mutex::new(State::default()),
            tools: Mutex::new(Vec::new()),
            remotes: Mutex::new(Vec::new()),
            pages: Mutex::new(HashMap::new()),
        })
    }

    /// The tools as of the last look (what `find` answers with).
    pub(crate) fn cached(&self) -> Vec<Arc<dyn Tool>> {
        self.tools
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) async fn status(&self) -> Status {
        let st = self.state.lock().await;
        Status {
            connected: st.conn.as_ref().is_some_and(|c| !c.service.is_closed()),
            failure: st.failure.clone(),
            tools: self.cached().len(),
        }
    }

    /// The tools of this server, connecting first if need be; none while it cannot be reached.
    pub(crate) async fn tools(self: &Arc<Self>, db: &Db) -> Vec<Arc<dyn Tool>> {
        match self.ready(db, false).await {
            Ok(_) => self.cached(),
            Err(_) => Vec::new(),
        }
    }

    /// Connect right now (a fresh connection, no waiting out a pause) and say what the server offers.
    pub(crate) async fn test(self: &Arc<Self>, db: &Db) -> Result<Vec<Arc<dyn Tool>>> {
        self.ready(db, true).await?;
        Ok(self.cached())
    }

    /// Let the connection go (the child process ends with it).
    /// The tools hold the slot, so they are dropped too, or nothing would ever free it.
    pub(crate) async fn close(&self) {
        let mut st = self.state.lock().await;
        st.conn = None;
        self.tools
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.remotes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    async fn ready(self: &Arc<Self>, db: &Db, fresh: bool) -> Result<Arc<Conn>> {
        let mut st = self.state.lock().await;
        if fresh {
            st.conn = None;
            st.retry_at = None;
        }
        if let Some(conn) = st.conn.clone() {
            if !conn.service.is_closed() {
                if conn.changed.swap(false, Ordering::SeqCst) {
                    self.reload(&conn).await?;
                }
                return Ok(conn);
            }
            st.conn = None;
        }
        if let (Some(at), Some(why)) = (st.retry_at, st.failure.clone())
            && Instant::now() < at
        {
            return Err(why);
        }
        let made = match self.connect(db).await {
            Ok(conn) => self.reload(&conn).await.map(|()| conn),
            Err(e) => Err(e),
        };
        match made {
            Ok(conn) => {
                (st.failures, st.retry_at, st.failure) = (0, None, None);
                st.conn = Some(conn.clone());
                Ok(conn)
            }
            Err(e) => {
                st.failures += 1;
                let wait = self
                    .pause
                    .saturating_mul(2u32.saturating_pow(st.failures - 1));
                st.retry_at = Some(Instant::now() + wait.min(MAX_PAUSE));
                st.failure = Some(e.clone());
                Err(e)
            }
        }
    }

    async fn connect(&self, db: &Db) -> Result<Arc<Conn>> {
        let changed = Arc::new(AtomicBool::new(false));
        let watcher = Watcher(changed.clone());
        let started = match self.row.transport.as_str() {
            "stdio" => self.start_stdio(db, watcher).await?,
            "http" => self.start_http(db, watcher).await?,
            other => return Err(Error::BadConfig(format!("transport {other}"))),
        };
        Ok(Arc::new(Conn {
            service: started,
            changed,
        }))
    }

    async fn start_stdio(
        &self,
        db: &Db,
        watcher: Watcher,
    ) -> Result<RunningService<RoleClient, Watcher>> {
        if self.row.command.trim().is_empty() {
            return Err(Error::BadConfig("no command".into()));
        }
        let env = resolve(self.secrets.as_ref(), db, &self.row.env).await?;
        // the program and its arguments as given, no shell in between
        let mut cmd = tokio::process::Command::new(&self.row.command);
        cmd.args(&self.row.args);
        cmd.envs(env);
        let (child, _) = TokioChildProcess::builder(cmd)
            .stderr(Stdio::null())
            .spawn()
            .map_err(connect_error)?;
        tokio::time::timeout(CONNECT, watcher.serve(child))
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(connect_error)
    }

    async fn start_http(
        &self,
        db: &Db,
        watcher: Watcher,
    ) -> Result<RunningService<RoleClient, Watcher>> {
        let url = self.row.url.trim();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(Error::BadConfig("no address".into()));
        }
        let mut headers = HashMap::new();
        for (name, value) in resolve(self.secrets.as_ref(), db, &self.row.headers).await? {
            let name = http::HeaderName::from_bytes(name.as_bytes())
                .map_err(|e| Error::BadConfig(e.to_string()))?;
            let value =
                http::HeaderValue::from_str(&value).map_err(|e| Error::BadConfig(e.to_string()))?;
            headers.insert(name, value);
        }
        let config = StreamableHttpClientTransportConfig::with_uri(url).custom_headers(headers);
        let transport = StreamableHttpClientTransport::from_config(config);
        tokio::time::timeout(CONNECT, watcher.serve(transport))
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(connect_error)
    }

    /// Ask the server for its tools and keep them.
    async fn reload(self: &Arc<Self>, conn: &Conn) -> Result<()> {
        let listed = tokio::time::timeout(CONNECT, conn.service.list_all_tools())
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(connect_error)?;
        let mut tools: Vec<Arc<dyn Tool>> = Vec::new();
        let mut remotes = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for item in listed {
            let value = serde_json::to_value(&item).map_err(connect_error)?;
            let Some(remote) = Remote::from_json(&value) else {
                continue;
            };
            let name = tool_name(&self.row.name, &remote.name);
            if !seen.insert(name.clone()) {
                continue;
            }
            remotes.push(remote.clone());
            // a tool only a screen may call is never offered to a Bot (nor to an external agent through it)
            if remote.ui.model {
                tools.push(Arc::new(McpTool::new(name, remote, self.clone())));
            }
        }
        let tools = guarded(tools, &self.check);
        *self.tools.lock().unwrap_or_else(PoisonError::into_inner) = tools;
        *self.remotes.lock().unwrap_or_else(PoisonError::into_inner) = remotes;
        Ok(())
    }

    /// Call `remote` (the server's own name for the tool); the answer is the result as JSON.
    pub(crate) async fn call(
        self: &Arc<Self>,
        db: &Db,
        remote: &str,
        args: Value,
    ) -> Result<Value> {
        let conn = self.ready(db, false).await?;
        let params = serde_json::from_value(json!({
            "name": remote,
            "arguments": if args.is_object() { args } else { json!({}) },
        }))
        .map_err(connect_error)?;
        let result = match tokio::time::timeout(CALL, conn.service.call_tool(params)).await {
            Err(_) => return Err(Error::Timeout),
            Ok(Ok(result)) => result,
            Ok(Err(e)) => {
                // not tried again: the server may have done it before it went away
                if conn.service.is_closed() || matches!(e, rmcp::ServiceError::TransportClosed) {
                    self.state.lock().await.conn = None;
                }
                return Err(connect_error(e));
            }
        };
        serde_json::to_value(&result).map_err(connect_error)
    }
}

#[cfg(test)]
mod tests {
    use anybot_tools::BoxFuture;
    use anybot_tools::test_support::{AcceptAll, temp_db};
    use serde_json::json;

    use super::*;

    struct NoSecrets;

    impl Secrets for NoSecrets {
        fn reveal<'a>(&'a self, _db: &'a Db, _id: i64) -> BoxFuture<'a, Option<String>> {
            Box::pin(async { None })
        }
    }

    fn slot(transport: &str, command: &str, url: &str, pause: Duration) -> Arc<Slot> {
        let row = McpRow {
            id: 1,
            name: "s".into(),
            transport: transport.into(),
            command: command.into(),
            args: Vec::new(),
            env: json!({}),
            url: url.into(),
            headers: json!({}),
            enabled: true,
            created_ms: 0,
        };
        Slot::new(row, Arc::new(NoSecrets), Arc::new(AcceptAll), pause)
    }

    #[tokio::test]
    async fn a_setup_that_cannot_work_is_a_bad_config_and_is_not_tried_again_during_the_pause() {
        let db = temp_db("mcp-slot-pause");
        let s = slot("stdio", " ", "", Duration::from_secs(600));
        let first = s.test(&db).await.err().unwrap();
        assert!(matches!(first, Error::BadConfig(_)));
        // tools() honours the pause and answers with nothing, and the failure stays on show
        assert!(s.tools(&db).await.is_empty());
        let st = s.status().await;
        assert!(!st.connected && st.failure == Some(first) && st.tools == 0);
    }

    #[tokio::test]
    async fn an_unknown_transport_and_a_bad_address_are_refused_before_anything_starts() {
        let db = temp_db("mcp-slot-refuse");
        let odd = slot("pigeon", "", "", Duration::ZERO).test(&db).await;
        assert!(matches!(odd, Err(Error::BadConfig(_))));
        let url = slot("http", "", "gopher://x", Duration::ZERO)
            .test(&db)
            .await;
        assert!(matches!(url, Err(Error::BadConfig(_))));
    }
}
