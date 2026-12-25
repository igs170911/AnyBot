//! Reading a page in the Bot's own browser, when reading it plainly did not give the page.

use std::time::Duration;

use anybot_tools::ToolContext;

use super::WebFetch;
use crate::error::Error;
use crate::html::Fetched;
use crate::page::Page;
use crate::words;

/// How long a page has to load.
const LOAD_WAIT: Duration = Duration::from_secs(12);
/// How long the scripts of a page have to settle.
const SETTLE: Duration = Duration::from_secs(4);
/// The longest the whole read takes.
const TOTAL: Duration = Duration::from_secs(30);

/// The address, title and text a page shows, the status the server gave it, and its pictures.
const SHOWN: &str =
    "[location.href, document.title, (document.body && document.body.innerText) || '',
    (performance.getEntriesByType('navigation')[0] || {}).responseStatus || 0,
    [...document.images].filter(i => i.alt && i.naturalWidth >= 300 && i.naturalHeight >= 200)
      .slice(0, 12).map(i => [i.currentSrc || i.src, i.alt])]";

fn pictures(v: Option<&serde_json::Value>) -> Vec<(String, String)> {
    let all = v.and_then(|v| v.as_array()).into_iter().flatten();
    all.filter_map(|p| {
        Some((
            p.get(0)?.as_str()?.to_owned(),
            p.get(1)?.as_str()?.to_owned(),
        ))
    })
    .collect()
}

/// Open `url` in `page` and read what it shows.
pub(super) async fn shown(page: &Page, url: &str) -> Result<Fetched, String> {
    let why = |e: &Error| crate::tool::model_text(e);
    let got = tokio::time::timeout(TOTAL, async {
        match page.navigate(url, LOAD_WAIT).await {
            Ok(_) => {}
            Err(Error::Blocked) => return Err(page.state().take_blocked().join("\n")),
            Err(e) => return Err(why(&e)),
        }
        page.settle(SETTLE).await;
        page.evaluate(SHOWN).await.map_err(|e| why(&e))
    })
    .await;
    let v = got.map_err(|_| words::FETCH_TOO_SLOW.to_owned())??;
    let s = |i: usize| v.get(i).and_then(|x| x.as_str()).unwrap_or("").to_owned();
    let status = v.get(3).and_then(|x| x.as_u64()).unwrap_or(0);
    if status >= 400 {
        return Err(words::fetch_status(u16::try_from(status).unwrap_or(0)));
    }
    let text = s(2)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    Ok(Fetched {
        url: s(0),
        title: s(1),
        text,
        pictures: pictures(v.get(4)),
        too_big: false,
        html: true,
    })
}

impl WebFetch {
    /// Open `url` in a tab of this turn, read what it shows, and close the tab.
    pub(super) async fn in_browser(&self, url: &str, ctx: &ToolContext) -> Result<Fetched, String> {
        let browser = self
            .browser
            .as_ref()
            .ok_or_else(|| words::NO_BROWSER.to_owned())?;
        let why = |e: &Error| crate::tool::model_text(e);
        let profile = browser.profile_for(ctx, None).await.map_err(|e| why(&e))?;
        let page = browser.new_page(ctx, &profile).await.map_err(|e| why(&e))?;
        let got = shown(&page, url).await;
        browser.close_page(ctx, &page).await;
        got
    }
}
