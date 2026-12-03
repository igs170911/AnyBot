//! `web_fetch`: the text of a public web page without opening the browser
//! (FR-br-23). Every redirect is checked again, local and internal addresses
//! are never read, and the size, time and number of redirects are limited.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use anybot_tools::{BoxFuture, Gate, GateCall, Tool, ToolContext, ToolOutput, Verdict};
use serde_json::{Value, json};

use crate::guard::hard_block;
use crate::html::{self, Fetched};
use crate::words;

/// Most redirects followed.
const MAX_REDIRECTS: usize = 10;
/// The longest a fetch takes, redirects included.
const MAX_TIME: Duration = Duration::from_secs(20);
/// Most bytes read.
const MAX_BYTES: usize = 3 * 1024 * 1024;
/// Most characters handed to the model.
const MAX_CHARS: usize = 20_000;

/// Whether `ip` is this machine or an internal network.
pub fn internal_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || (o[0] == 100 && (64..128).contains(&o[1]))
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
                || v6
                    .to_ipv4_mapped()
                    .is_some_and(|v4| internal_ip(IpAddr::V4(v4)))
        }
    }
}

/// The tool.
pub struct WebFetch {
    gate: Arc<dyn Gate>,
    allow_local: bool,
    asked: AtomicU32,
}

impl WebFetch {
    /// A fetcher that asks `gate` before it follows a redirect to another site.
    pub fn new(gate: Arc<dyn Gate>) -> Self {
        Self {
            gate,
            allow_local: false,
            asked: AtomicU32::new(0),
        }
    }

    /// Tests read from a server on this machine.
    #[cfg(test)]
    fn local(mut self) -> Self {
        self.allow_local = true;
        self
    }

    /// The addresses of `url`'s host, or why it must not be read.
    async fn check(&self, url: &url::Url) -> Result<Vec<SocketAddr>, String> {
        if let Some(why) = hard_block(url.as_str()) {
            return Err(why);
        }
        let host = url.host_str().unwrap_or_default().trim_matches(['[', ']']);
        let port = url.port_or_known_default().unwrap_or(80);
        let found: Vec<SocketAddr> = tokio::net::lookup_host((host, port))
            .await
            .map_err(|e| words::fetch_failed(&e.to_string()))?
            .collect();
        if found.is_empty() {
            return Err(words::fetch_failed("no address"));
        }
        if !self.allow_local && found.iter().any(|a| internal_ip(a.ip())) {
            return Err(words::FETCH_INTERNAL.to_owned());
        }
        Ok(found)
    }

    async fn ask(&self, ctx: &ToolContext, url: &str) -> Result<(), String> {
        let n = self.asked.fetch_add(1, Ordering::Relaxed);
        let call = GateCall {
            bot_id: ctx.bot_id,
            thread_id: ctx.thread_id,
            turn_id: ctx.turn_id,
            step: ctx.step,
            call_id: format!("{}~fetch{n}", ctx.call_id),
            tool: "web_fetch".to_owned(),
            category: Some("browser".to_owned()),
            args: json!({ "action": "open", "url": url }),
            stop: ctx.stop.clone(),
        };
        match self.gate.check(&call).await {
            Verdict::Allow(_) => Ok(()),
            Verdict::Deny(why) => Err(why),
        }
    }

    /// Follow the address (and its redirects) and read the page.
    async fn get(&self, start: &str, ctx: &ToolContext) -> Result<Fetched, String> {
        let mut url = url::Url::parse(start).map_err(|_| words::BAD_URL.to_owned())?;
        for hop in 0..=MAX_REDIRECTS {
            let addrs = self.check(&url).await.map_err(|why| {
                if hop == 0 {
                    why
                } else {
                    words::fetch_redirect_blocked(url.as_str(), &why)
                }
            })?;
            let host = url.host_str().unwrap_or_default().to_owned();
            // connect to the very address that was checked
            let client = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .resolve_to_addrs(&host, &addrs)
                .build()
                .map_err(|e| words::fetch_failed(&e.to_string()))?;
            let mut resp = client
                .get(url.clone())
                .header(
                    "Accept",
                    "text/html,text/plain,application/json;q=0.9,*/*;q=0.5",
                )
                .send()
                .await
                .map_err(|e| words::fetch_failed(&e.to_string()))?;
            if resp.status().is_redirection() {
                let to = resp
                    .headers()
                    .get("location")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|l| url.join(l).ok())
                    .ok_or_else(|| words::fetch_status(resp.status().as_u16()))?;
                if to.host_str() != url.host_str() {
                    self.ask(ctx, to.as_str())
                        .await
                        .map_err(|why| words::fetch_redirect_blocked(to.as_str(), &why))?;
                }
                url = to;
                continue;
            }
            if !resp.status().is_success() {
                return Err(words::fetch_status(resp.status().as_u16()));
            }
            let kind = resp
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("text/html")
                .to_owned();
            if !html::is_text(&kind) {
                return Err(words::FETCH_NOT_TEXT.to_owned());
            }
            let mut body = Vec::new();
            let mut cut = false;
            while let Some(chunk) = resp
                .chunk()
                .await
                .map_err(|e| words::fetch_failed(&e.to_string()))?
            {
                body.extend_from_slice(&chunk);
                if body.len() >= MAX_BYTES {
                    body.truncate(MAX_BYTES);
                    cut = true;
                    break;
                }
            }
            let mut page = html::read(&body, &kind);
            page.url = url.to_string();
            page.too_big = cut;
            return Ok(page);
        }
        Err(words::FETCH_TOO_MANY_REDIRECTS.to_owned())
    }

    async fn run_fetch(&self, args: &Value, ctx: &ToolContext) -> ToolOutput {
        let raw = args.get("url").and_then(Value::as_str).unwrap_or("");
        let Some(url) = crate::act::normalize(raw) else {
            return ToolOutput::error(words::BAD_URL);
        };
        match tokio::time::timeout(MAX_TIME, self.get(&url, ctx)).await {
            Err(_) => ToolOutput::error(words::FETCH_TOO_SLOW),
            Ok(Err(why)) => ToolOutput::error(why),
            Ok(Ok(page)) => {
                let mut text: String = page.text.chars().take(MAX_CHARS).collect();
                if page.text.chars().count() > MAX_CHARS {
                    text.push_str(words::TEXT_CUT);
                }
                if page.too_big {
                    text.push('\n');
                    text.push_str(words::FETCH_BIG);
                }
                ToolOutput::ok(format!(
                    "{}\n\n{text}",
                    words::page_head(&page.url, &page.title)
                ))
            }
        }
    }
}

impl Tool for WebFetch {
    fn name(&self) -> &str {
        "web_fetch"
    }
    fn description(&self) -> &str {
        words::FETCH_DESC
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "url": { "type": "string", "description": words::FETCH_ARG_URL } },
            "required": ["url"]
        })
    }
    fn category(&self) -> Option<&str> {
        Some("browser")
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move { self.run_fetch(&args, &ctx).await })
    }
}

#[cfg(test)]
mod tests;
