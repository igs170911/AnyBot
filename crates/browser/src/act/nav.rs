//! Getting somewhere and waiting: open, back, tabs, wait.

use std::time::Duration;

use anybot_store::BrowserProfile;
use anybot_tools::{ToolContext, ToolOutput};
use serde_json::{Value, json};

use super::{Snapshot, arg, int, num, report};
use crate::error::{Error, Result};
use crate::page::Page;
use crate::pool::{Browser, TabView};
use crate::read::{Mode, read};
use crate::words;

/// The longest a `wait` may be, in seconds.
const WAIT_MAX: f64 = 60.0;
/// How long a `wait` for words waits when no seconds are given.
const WAIT_TEXT: f64 = 20.0;

/// `url` as an address a browser may open: a missing scheme means https.
pub fn normalize(url: &str) -> Option<String> {
    let u = url.trim();
    if u.is_empty() || u.contains(char::is_whitespace) {
        return None;
    }
    let full = if u.contains("://") {
        u.to_owned()
    } else {
        format!("https://{u}")
    };
    let parsed = url::Url::parse(&full).ok()?;
    matches!(parsed.scheme(), "http" | "https").then(|| parsed.to_string())
}

/// Seconds a navigation waits for a page to load (setting `browser.open_wait_s`).
pub(crate) async fn open_wait(browser: &Browser) -> Duration {
    let ctx = anybot_store::ViewCtx {
        bot: None,
        device: None,
    };
    let s = match browser.db().get_setting("browser.open_wait_s", ctx).await {
        Ok((v, _)) => v.as_u64().unwrap_or(12),
        Err(_) => 12,
    };
    Duration::from_secs(s.max(1))
}

/// The tab an action works on: the one numbered by `tab`, else the current one.
pub async fn page_of(browser: &Browser, args: &Value, ctx: &ToolContext) -> Result<Page> {
    browser.page(ctx, int(args, "tab")).await
}

fn refused(page: &Page, url: &str) -> Error {
    let why = page.state().take_blocked();
    Error::Other(if why.is_empty() {
        words::blocked_by_gate(url, "")
    } else {
        why.join("\n")
    })
}

async fn open(browser: &Browser, args: &Value, ctx: &ToolContext) -> Result<ToolOutput> {
    let raw = arg(args, "url").ok_or_else(|| Error::Other(words::need("url")))?;
    let url = normalize(raw).ok_or_else(|| Error::Other(words::BAD_URL.to_owned()))?;
    let profile = browser.profile_for(ctx, arg(args, "profile")).await?;
    let reuse = args.get("new_tab").and_then(Value::as_bool) != Some(true);
    let named = arg(args, "profile").is_some_and(|n| !n.trim().is_empty());
    let page = match browser.page(ctx, int(args, "tab")).await {
        Ok(p) if int(args, "tab").is_some() => p,
        Ok(p) if reuse && !other_profile(&p, &profile, named) => p,
        _ => browser.new_page(ctx, &profile).await?,
    };
    let wait = open_wait(browser).await;
    let loaded = match page.navigate(&url, wait).await {
        Ok(l) => l,
        Err(Error::Blocked) => return Err(refused(&page, &url)),
        Err(e) => return Err(e),
    };
    page.settle(super::SETTLE_MAX).await;
    // the page comes back as a read does (text and numbered elements): no extra read call (#696, after ab2)
    let mut text = match read(&page, Mode::Text, None, 0).await {
        Ok(seen) => seen,
        Err(_) => {
            let (now, title) = page.url_title().await;
            words::opened(&now, &title)
        }
    };
    if !loaded {
        text.push('\n');
        text.push_str(&words::still_loading(wait.as_secs()));
    }
    for why in page.state().take_blocked() {
        text.push('\n');
        text.push_str(&why);
    }
    if let Some((now, others)) = browser
        .profiles_besides(ctx, page.state().profile_id())
        .await
    {
        text.push('\n');
        text.push_str(&words::other_profiles(&now, &others));
    }
    Ok(ToolOutput::ok(text))
}

/// Whether `page` is in another profile than the one `open` was asked for by
/// name: going on in it would open the page logged in as the wrong account.
fn other_profile(page: &Page, wanted: &BrowserProfile, named: bool) -> bool {
    named && page.state().profile_id() != wanted.id
}

async fn back(browser: &Browser, args: &Value, ctx: &ToolContext) -> Result<ToolOutput> {
    let page = page_of(browser, args, ctx).await?;
    let before = Snapshot::of(&page).await;
    let hist = page.cmd("Page.getNavigationHistory", json!({})).await?;
    let index = hist
        .get("currentIndex")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let entries = hist.get("entries").and_then(Value::as_array);
    let target = entries.and_then(|e| e.get(usize::try_from(index - 1).ok()?));
    let Some(target) = target else {
        return Ok(ToolOutput::error(words::NO_BACK));
    };
    let url = target.get("url").and_then(Value::as_str).unwrap_or("");
    page.check_nav(url).await.map_err(Error::Other)?;
    let id = target.get("id").and_then(Value::as_i64).unwrap_or(0);
    page.cmd("Page.navigateToHistoryEntry", json!({ "entryId": id }))
        .await?;
    Ok(ToolOutput::ok(report(&page, &before).await))
}

async fn tabs(browser: &Browser, ctx: &ToolContext) -> ToolOutput {
    let list: Vec<TabView> = browser.tabs(ctx).await;
    if list.is_empty() {
        return ToolOutput::ok(words::NO_TABS);
    }
    let lines: Vec<String> = list
        .iter()
        .map(|t| words::tab_line(t.n, t.current, &t.url, &t.title))
        .collect();
    ToolOutput::ok(lines.join("\n"))
}

async fn wait(browser: &Browser, args: &Value, ctx: &ToolContext) -> Result<ToolOutput> {
    let page = page_of(browser, args, ctx).await?;
    if let Some(want) = arg(args, "text") {
        return wait_for(&page, want, args, ctx).await;
    }
    let before = Snapshot::of(&page).await;
    let secs = num(args, "seconds").unwrap_or(1.0).clamp(0.0, WAIT_MAX);
    let mut stop = ctx.stop.clone();
    tokio::select! {
        () = tokio::time::sleep(Duration::from_secs_f64(secs)) => {}
        _ = stop.wait_for(|v| *v) => return Ok(ToolOutput::error(words::WAIT_STOPPED)),
    }
    page.settle(Duration::from_millis(500)).await;
    let waited = words::waited_secs(secs);
    let after = super::changes(&page, &before).await;
    Ok(ToolOutput::ok(format!("{waited}\n{after}")))
}

/// Wait until the page's text shows `want` (at most `seconds`, default 20), looking twice a second.
async fn wait_for(page: &Page, want: &str, args: &Value, ctx: &ToolContext) -> Result<ToolOutput> {
    let secs = num(args, "seconds")
        .unwrap_or(WAIT_TEXT)
        .clamp(1.0, WAIT_MAX);
    let start = std::time::Instant::now();
    let mut stop = ctx.stop.clone();
    loop {
        let shows = page
            .evaluate(super::LOOK)
            .await
            .ok()
            .and_then(|v| v.get(2).and_then(Value::as_str).map(|t| t.contains(want)));
        if shows == Some(true) {
            return Ok(ToolOutput::ok(words::text_appeared(
                want,
                start.elapsed().as_secs_f64(),
            )));
        }
        if start.elapsed().as_secs_f64() >= secs {
            return Ok(ToolOutput::error(words::text_not_appeared(want, secs)));
        }
        tokio::select! {
            () = tokio::time::sleep(Duration::from_millis(500)) => {}
            _ = stop.wait_for(|v| *v) => return Ok(ToolOutput::error(words::WAIT_STOPPED)),
        }
    }
}

/// Run one of open, back, tabs, wait.
pub async fn run(
    browser: &Browser,
    action: &str,
    args: &Value,
    ctx: &ToolContext,
) -> Result<ToolOutput> {
    match action {
        "open" => open(browser, args, ctx).await,
        "back" => back(browser, args, ctx).await,
        "tabs" => Ok(tabs(browser, ctx).await),
        _ => wait(browser, args, ctx).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_without_a_scheme_is_https_and_other_schemes_are_refused() {
        assert_eq!(
            normalize("example.com").as_deref(),
            Some("https://example.com/")
        );
        assert_eq!(
            normalize(" http://127.0.0.1:8080/a?b=1 ").as_deref(),
            Some("http://127.0.0.1:8080/a?b=1")
        );
        assert_eq!(normalize("file:///etc/passwd"), None);
        assert_eq!(normalize("javascript:alert(1)"), None);
        assert_eq!(normalize("two words"), None);
        assert_eq!(normalize(""), None);
    }
}
