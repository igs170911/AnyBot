//! `anybot`: the tool a Bot changes AnyBot itself with. It sends the request to the same
//! `/api` the management pages use, inside this process, so every check, event and live update
//! is the one the pages already have; only the way in is a Bot instead of a device.

mod blocked;
mod text;

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anybot_tools::{BoxFuture, Note, Tool, ToolContext, ToolOutput, clip};
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, header};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use crate::state::AppState;

/// How long one request may take.
const TIMEOUT: Duration = Duration::from_secs(30);

/// Put on a request by this tool only: the guard then takes the request as the Bot's own. It cannot
/// come in from outside, because a request from the network has no way to carry it.
#[derive(Debug, Clone)]
pub(crate) struct BotCaller {
    pub(crate) bot_id: i64,
    pub(crate) name: String,
}

/// The tool. The router is handed over with [`ManageTool::bind`] once the state is finished.
#[derive(Debug, Clone, Default)]
pub struct ManageTool {
    app: Arc<OnceLock<Router>>,
}

impl ManageTool {
    /// Give the tool the finished state; requests go through the `/api` built on it.
    pub fn bind(&self, state: AppState) {
        let app = Router::new()
            .nest("/api", crate::api::router(state.clone()))
            .with_state(state);
        let _ = self.app.set(app);
    }

    async fn call(&self, args: Value, ctx: &ToolContext) -> Result<ToolOutput, String> {
        let app = self.app.get().ok_or("AnyBot is still starting")?.clone();
        let method = args
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or("GET")
            .to_uppercase();
        let method = Method::from_bytes(method.as_bytes())
            .ok()
            .filter(|m| matches!(m.as_str(), "GET" | "POST" | "PUT" | "PATCH" | "DELETE"))
            .ok_or("method must be GET, POST, PUT, PATCH or DELETE")?;
        let raw = args.get("path").and_then(Value::as_str).unwrap_or("");
        if let Some(why) = blocked::check(raw) {
            return Err(why);
        }
        let uri = format!("/api{}", with_query(raw));
        let name = match ctx.db.get_bot(ctx.bot_id).await {
            Ok(Some(b)) => b.name,
            _ => String::new(),
        };
        let mut req = Request::builder().method(&method).uri(uri);
        let body = match args.get("body").filter(|b| !b.is_null()) {
            Some(b) => {
                req = req.header(header::CONTENT_TYPE, "application/json");
                Body::from(b.to_string())
            }
            None => Body::empty(),
        };
        let mut req = req.body(body).map_err(|e| format!("bad path: {e}"))?;
        req.extensions_mut().insert(BotCaller {
            bot_id: ctx.bot_id,
            name,
        });
        let res = tokio::time::timeout(TIMEOUT, app.oneshot(req))
            .await
            .map_err(|_| "the request took longer than 30 seconds".to_owned())?
            .map_err(|e| e.to_string())?;
        let status = res.status();
        let bytes = res
            .into_body()
            .collect()
            .await
            .map_err(|e| e.to_string())?
            .to_bytes();
        let text = format!("{}\n{}", status.as_u16(), String::from_utf8_lossy(&bytes));
        let text = clip(text.trim_end());
        Ok(if status.is_success() {
            ToolOutput::ok(text)
        } else {
            ToolOutput::error(text)
        })
    }
}

/// The path and query as written, with exactly one leading `/` and without `/api`.
fn with_query(raw: &str) -> String {
    let (path, query) = raw
        .trim()
        .split_once('?')
        .map_or((raw.trim(), ""), |(p, q)| (p, q));
    let clean = anybot_gate::clean_path(path);
    if query.is_empty() {
        clean
    } else {
        format!("{clean}?{query}")
    }
}

impl Tool for ManageTool {
    fn name(&self) -> &str {
        "anybot"
    }

    fn description(&self) -> &str {
        text::DESC
    }

    fn notes(&self) -> &[Note] {
        text::NOTES
    }

    fn schema(&self) -> Value {
        text::schema()
    }

    fn category(&self) -> Option<&str> {
        Some("manage")
    }

    fn kind(&self) -> Option<&'static str> {
        Some("write")
    }

    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            match self.call(args, &ctx).await {
                Ok(out) => out,
                Err(why) => ToolOutput::error(why),
            }
        })
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod real_tests;
