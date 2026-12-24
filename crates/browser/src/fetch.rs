//! `web_fetch`: the text of a public web page without opening the browser
//! (FR-br-23). Every redirect is checked again, local and internal addresses
//! are never read, and the size, time and number of redirects are limited.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anybot_tools::{
    BoxFuture, Gate, GateCall, Tool, ToolContext, ToolOutput, Verdict, internal_ip,
};
use serde_json::{Value, json};

use crate::guard::hard_block;
use crate::html::{self, Fetched};
use crate::pool::Browser;
use crate::ua;
use crate::words;

mod browser;
mod picture;
mod plain;

pub use plain::Unread;

/// Most redirects followed.
const MAX_REDIRECTS: usize = 10;
/// The longest a fetch takes, redirects included.
const MAX_TIME: Duration = Duration::from_secs(20);
/// Most bytes read.
const MAX_BYTES: usize = 3 * 1024 * 1024;
/// Most characters handed to the model.
const MAX_CHARS: usize = 20_000;

/// A page with fewer characters than this may be one that fills itself in with scripts.
const THIN_CHARS: usize = 200;
/// What a browser asks for first.
const ACCEPT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,text/plain;q=0.8,application/json;q=0.7,*/*;q=0.5";

/// A page that could not be read, and whether a real browser may do better.
struct Miss {
    why: String,
    /// What the site answered, when that is why.
    status: Option<u16>,
    /// Where the page moved to, when that is another site a look without a Bot does not follow.
    moved: Option<String>,
}

impl Miss {
    /// The site refused or throttled a program.
    fn browser_may_help(&self) -> bool {
        matches!(self.status, Some(403 | 429 | 503))
    }
}

impl From<String> for Miss {
    fn from(why: String) -> Self {
        Self {
            why,
            status: None,
            moved: None,
        }
    }
}

/// The tool.
pub struct WebFetch {
    gate: Arc<dyn Gate>,
    allow_local: bool,
    asked: AtomicU32,
    browser: Option<Browser>,
    /// Each Bot's own cookies.
    jars: Mutex<HashMap<i64, Arc<reqwest::cookie::Jar>>>,
}

impl WebFetch {
    /// A fetcher that asks `gate` before it follows a redirect to another site.
    pub fn new(gate: Arc<dyn Gate>) -> Self {
        Self {
            gate,
            allow_local: false,
            asked: AtomicU32::new(0),
            browser: None,
            jars: Mutex::new(HashMap::new()),
        }
    }

    /// Read pages that refuse a program, or fill themselves in with scripts, in this browser.
    #[must_use]
    pub fn with_browser(mut self, browser: Browser) -> Self {
        self.browser = Some(browser);
        self
    }

    fn jar(&self, bot_id: i64) -> Arc<reqwest::cookie::Jar> {
        let Ok(mut all) = self.jars.lock() else {
            return Arc::default();
        };
        all.entry(bot_id).or_default().clone()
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

    /// Whether a redirect to another site is followed: the Bot's gate says,
    /// or, without a Bot, only the same site with or without `www.`.
    async fn leave(
        &self,
        from: &url::Url,
        to: &url::Url,
        ctx: Option<&ToolContext>,
    ) -> Result<(), Miss> {
        if to.host_str() == from.host_str() {
            return Ok(());
        }
        let Some(ctx) = ctx else {
            let bare = |u: &url::Url| {
                let h = u.host_str().unwrap_or_default();
                h.strip_prefix("www.").unwrap_or(h).to_owned()
            };
            if bare(from) == bare(to) {
                return Ok(());
            }
            return Err(Miss {
                why: String::new(),
                status: None,
                moved: Some(to.to_string()),
            });
        };
        let asked = self.ask(ctx, to.as_str()).await;
        asked.map_err(|why| words::fetch_redirect_blocked(to.as_str(), &why).into())
    }

    /// A request like a browser's, to the very addresses that were checked; no redirect is followed.
    fn request(
        &self,
        url: &url::Url,
        addrs: &[SocketAddr],
        jar: Arc<reqwest::cookie::Jar>,
        accept: &str,
    ) -> Result<reqwest::RequestBuilder, String> {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(ua::chrome(ua::FETCH_CHROME))
            .cookie_provider(jar)
            .resolve_to_addrs(url.host_str().unwrap_or_default(), addrs)
            .build()
            .map_err(|e| words::fetch_failed(&e.to_string()))?;
        Ok(client
            .get(url.clone())
            .header("Accept", accept)
            .header("Accept-Language", ua::ACCEPT_LANGUAGE))
    }

    /// Follow the address (and its redirects) and read the page; `ctx` is
    /// the Bot that reads it, if one does.
    async fn get(&self, start: &str, ctx: Option<&ToolContext>) -> Result<Fetched, Miss> {
        let mut url = url::Url::parse(start).map_err(|_| words::BAD_URL.to_owned())?;
        let jar = ctx.map_or_else(Arc::default, |c| self.jar(c.bot_id));
        for hop in 0..=MAX_REDIRECTS {
            let addrs = self.check(&url).await.map_err(|why| {
                if hop == 0 {
                    why
                } else {
                    words::fetch_redirect_blocked(url.as_str(), &why)
                }
            })?;
            let mut resp = self
                .request(&url, &addrs, jar.clone(), ACCEPT)?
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
                self.leave(&url, &to, ctx).await?;
                url = to;
                continue;
            }
            if !resp.status().is_success() {
                let code = resp.status().as_u16();
                return Err(Miss {
                    why: words::fetch_status(code),
                    status: Some(code),
                    moved: None,
                });
            }
            let kind = resp
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("text/html")
                .to_owned();
            if !html::is_text(&kind) {
                return Err(words::FETCH_NOT_TEXT.to_owned().into());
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
        Err(words::FETCH_TOO_MANY_REDIRECTS.to_owned().into())
    }

    /// The page, read plainly; or in the browser when the site refuses a
    /// program or the page is empty until its scripts run.
    async fn read_page(&self, url: &str, ctx: &ToolContext) -> Result<(Fetched, bool), String> {
        let plain = match tokio::time::timeout(MAX_TIME, self.get(url, Some(ctx))).await {
            Err(_) => return Err(words::FETCH_TOO_SLOW.to_owned()),
            Ok(Err(miss)) if !miss.browser_may_help() => return Err(miss.why),
            Ok(r) => r,
        };
        let thin = match &plain {
            Ok(p) => p.html && p.text.chars().count() < THIN_CHARS,
            Err(_) => true,
        };
        if thin && self.browser.is_some() {
            match self.in_browser(url, ctx).await {
                Ok(page)
                    if plain
                        .as_ref()
                        .map_or(true, |p| page.text.len() > p.text.len()) =>
                {
                    return Ok((page, true));
                }
                _ => {}
            }
        }
        plain.map(|p| (p, false)).map_err(|m| m.why)
    }

    async fn run_fetch(&self, args: &Value, ctx: &ToolContext) -> ToolOutput {
        let raw = args.get("url").and_then(Value::as_str).unwrap_or("");
        let Some(url) = crate::act::normalize(raw) else {
            return ToolOutput::error(words::BAD_URL);
        };
        match self.read_page(&url, ctx).await {
            Err(why) => ToolOutput::error(why),
            Ok((page, in_browser)) => {
                let mut text: String = page.text.chars().take(MAX_CHARS).collect();
                if page.text.chars().count() > MAX_CHARS {
                    text.push_str(words::TEXT_CUT);
                }
                if page.too_big {
                    text.push('\n');
                    text.push_str(words::FETCH_BIG);
                }
                let pictures = match self.browser.as_ref().filter(|b| b.names_pictures()) {
                    Some(b) => picture::named(b.db(), &page.url, page.pictures).await,
                    None => String::new(),
                };
                let via = if in_browser {
                    format!("\n{}", words::FETCH_VIA_BROWSER)
                } else {
                    String::new()
                };
                ToolOutput::ok(format!(
                    "{}{via}{pictures}\n\n{text}",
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
mod browser_tests;
#[cfg(test)]
mod tests;
