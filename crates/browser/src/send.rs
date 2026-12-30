//! Posting, with guards (FR-br-16 to FR-br-21): what counts as a send, the log
//! that stops a profile answering one article twice (new posts from one page are
//! not repeats, INV-br-3), the gate's "submit" rule,
//! and the re-read after the step that decides what is written down.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anybot_store::{NewBrowserPost, Repeat};
use anybot_tools::ToolContext;
use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::page::Page;
use crate::pool::Browser;
use crate::words;

mod check;
#[cfg(test)]
mod tests;

const OUTBOX: &str = include_str!("js/outbox.js");
const AFTER: &str = include_str!("js/after.js");
/// Characters of the words looked for on the page after a send.
const EXCERPT_CHARS: usize = 20;
/// Characters of the words kept in the log.
const KEPT_CHARS: usize = 200;
/// How often the page is read again while confirming.
const POLL: Duration = Duration::from_millis(300);
/// A box that still holds the words after this long is "not sent" without waiting out the rest.
const LEFT_AFTER: Duration = Duration::from_secs(2);
const DAY_MS: i64 = 24 * 3600 * 1000;

/// How a step may send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// A click on a button; `word` says its text is one of the send words.
    Click { word: bool },
    /// `type` with `submit`, or `press` Enter: a send only from a multi-line box.
    Enter,
}

pub use anybot_store::is_send_word;

/// Whether a query name only says where a visitor came from.
fn tracking(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with("utm_")
        || matches!(
            n.as_str(),
            "fbclid" | "gclid" | "mc_cid" | "mc_eid" | "ref" | "ref_src"
        )
}

/// The article an address means, in one shape: no `#fragment`, no trailing `/`, no tracking parameters, host in lower case.
pub fn post_key(url: &str) -> String {
    let u = url.split_once('#').map_or(url, |(u, _)| u).trim();
    match url::Url::parse(u) {
        Ok(p) => {
            let host = p.host_str().unwrap_or("").to_lowercase();
            let host = host.strip_prefix("www.").unwrap_or(&host).to_owned();
            let host = match p.port() {
                Some(port) => format!("{host}:{port}"),
                None => host,
            };
            let path = p.path().trim_end_matches('/');
            let mut kept: Vec<String> = p
                .query_pairs()
                .filter(|(k, _)| !tracking(k))
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            kept.sort();
            if kept.is_empty() {
                format!("{host}{path}")
            } else {
                format!("{host}{path}?{}", kept.join("&"))
            }
        }
        Err(_) => u.to_owned(),
    }
}

/// The site of an address (its host name).
pub fn site_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|p| p.host_str().map(str::to_lowercase))
        .unwrap_or_default()
}

/// The few words looked for on the page after sending: the first line with words, links left out.
pub fn excerpt(text: &str) -> String {
    let clean = |l: &str| -> String {
        l.split_whitespace()
            .filter(|w| !(w.starts_with("http://") || w.starts_with("https://")))
            .collect::<Vec<_>>()
            .join(" ")
    };
    text.lines()
        .map(clean)
        .find(|l| l.chars().count() >= 4)
        .or_else(|| text.lines().map(clean).find(|l| !l.is_empty()))
        .unwrap_or_default()
        .chars()
        .take(EXCERPT_CHARS)
        .collect()
}

/// The words as the log keeps them.
fn kept(text: &str) -> String {
    text.chars().take(KEPT_CHARS).collect()
}

fn now_ms() -> i64 {
    let d = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(d.as_millis()).unwrap_or(0)
}

/// A step that is about to send, remembered until the page is read again.
#[derive(Debug)]
pub struct Pending {
    post_key: String,
    site: String,
    text: String,
    links: Vec<String>,
    profile_id: i64,
    bot_id: i64,
    thread_id: i64,
}

fn strings(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// Before a step that may send: if it is a send, refuse a repeat and ask the gate.
/// `label` is what the gate hears about the button or field.
pub async fn before(
    browser: &Browser,
    page: &Page,
    ctx: &ToolContext,
    how: How,
    label: &str,
) -> Result<Option<Pending>> {
    let v = page.script(OUTBOX, &json!({})).await?;
    let has_text = v.get("hasText").and_then(Value::as_bool) == Some(true);
    let focused = v.get("focusedBox").and_then(Value::as_bool) == Some(true);
    let sends = has_text
        && match how {
            How::Click { word } => word,
            How::Enter => focused,
        };
    if !sends {
        return Ok(None);
    }
    let (url, _) = page.url_title().await;
    let p = Pending {
        post_key: post_key(&url),
        site: site_of(&url),
        text: v
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        links: strings(&v, "links"),
        profile_id: page.state().profile_id(),
        bot_id: ctx.bot_id,
        thread_id: ctx.thread_id,
    };
    let days = browser.int_setting("browser.post_keep_days", 60).await;
    let repeat = Repeat::at(&p.post_key, &kept(&p.text), days);
    let slip = repeat.is_slip();
    let seen = browser
        .db()
        .recent_browser_post(p.profile_id, &p.post_key, repeat)
        .await
        .map_err(|e| Error::Other(words::post_log_unreadable(&e.to_string())))?;
    if let Some(old) = seen {
        if slip {
            return Err(Error::Other(anybot_store::JUST_SENT.to_owned()));
        }
        let gone = (now_ms() - old.created_ms) / DAY_MS;
        return Err(Error::Other(words::already_replied(gone, &url)));
    }
    let known = browser.db().note_links(ctx.bot_id).await;
    let known = known.map_err(|e| Error::Other(e.to_string()))?;
    if let Some((cut, whole)) = anybot_store::cut_link(&p.text, &known) {
        return Err(Error::Other(anybot_store::cut_link_told(&cut, whole)));
    }
    check::run(browser, ctx, &p.text).await?;
    page.ask("submit", label).await.map_err(Error::Other)?;
    Ok(Some(p))
}

/// What the page showed after the send.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The words are still in the box.
    NotSent,
    /// Seen on the page, with the address of the post when it was found.
    Sent(String),
    /// Nothing seen yet.
    Unconfirmed,
}

async fn read_after(page: &Page, p: &Pending) -> Result<(bool, bool, String)> {
    let opts = json!({ "excerpt": excerpt(&p.text), "links": p.links });
    let v = page.script(AFTER, &opts).await?;
    let flag = |k: &str| v.get(k).and_then(Value::as_bool) == Some(true);
    let link = v.get("link").and_then(Value::as_str).unwrap_or("");
    Ok((flag("left"), flag("seen"), link.to_owned()))
}

/// Read the page again for up to `wait` and say what happened to the words (FR-br-20).
pub async fn confirm(page: &Page, p: &Pending, wait: Duration) -> Result<Outcome> {
    let start = Instant::now();
    loop {
        let (left, seen, link) = read_after(page, p).await?;
        let late = start.elapsed() >= wait;
        if !left && (seen || !link.is_empty()) {
            return Ok(Outcome::Sent(link));
        }
        if left && (late || start.elapsed() >= LEFT_AFTER) {
            return Ok(Outcome::NotSent);
        }
        if late {
            return Ok(Outcome::Unconfirmed);
        }
        tokio::time::sleep(POLL).await;
    }
}

/// After the step: re-read the page, write a confirmed send in the log, and add the result to `out`.
/// A log that cannot be written is an error (FR-br-21).
pub async fn after(browser: &Browser, page: &Page, p: Pending, out: String) -> Result<String> {
    let secs = browser.int_setting("browser.confirm_s", 8).await.max(1);
    let wait = Duration::from_secs(u64::try_from(secs).unwrap_or(8));
    let line = match confirm(page, &p, wait).await? {
        Outcome::NotSent => words::NOT_SENT.to_owned(),
        Outcome::Unconfirmed => words::SENT_UNCONFIRMED.to_owned(),
        Outcome::Sent(link) => {
            record(browser, &p, &link).await?;
            words::sent_ok(&p.post_key, &link)
        }
    };
    Ok(format!("{out}\n{line}"))
}

async fn record(browser: &Browser, p: &Pending, link: &str) -> Result<()> {
    let days = browser.int_setting("browser.post_keep_days", 60).await;
    let row = NewBrowserPost {
        profile_id: p.profile_id,
        bot_id: p.bot_id,
        thread_id: p.thread_id,
        site: p.site.clone(),
        post_url: p.post_key.clone(),
        sent_url: link.to_owned(),
        text: kept(&p.text),
    };
    browser
        .db()
        .record_browser_post(row, days)
        .await
        .map(|_| ())
        .map_err(|e| Error::Other(words::post_log_failed(&e.to_string())))
}

/// The `sent` action: what this profile posted lately.
pub async fn sent(browser: &Browser, args: &Value, ctx: &ToolContext) -> Result<String> {
    let profile = browser
        .profile_for(ctx, super::act::arg(args, "profile"))
        .await?;
    let days = browser.int_setting("browser.post_keep_days", 60).await;
    let filter = anybot_store::PostFilter {
        profile_id: Some(profile.id),
        from_ms: Some(now_ms() - days * DAY_MS),
        limit: Some(20),
        ..Default::default()
    };
    let posts = browser
        .db()
        .browser_posts(filter)
        .await
        .map_err(|e| Error::Other(words::post_log_unreadable(&e.to_string())))?;
    if posts.is_empty() {
        return Ok(words::no_posts(days));
    }
    let now = now_ms();
    let mut lines = vec![words::posts_head(posts.len(), &profile.name)];
    for p in &posts {
        let when = words::ago(now - p.created_ms);
        lines.push(words::post_line(&when, &p.post_url, &p.sent_url));
    }
    Ok(lines.join("\n"))
}
