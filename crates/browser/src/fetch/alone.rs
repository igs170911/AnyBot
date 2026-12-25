//! Reading a page in a browser of its own, when nobody's browser may be used: started for one page with an
//! empty profile, so it is signed in nowhere, and gone with everything it kept once the page is read. It goes
//! to public addresses only and never leaves the site.

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use anybot_tools::{Gate, internal_ip};
use serde_json::json;
use tokio::sync::Mutex;

use super::browser::shown;
use crate::error::Result;
use crate::guard::hard_block;
use crate::instance::Instance;
use crate::page::Page;
use crate::pool::Browser;
use crate::words;

/// One browser at a time: many workflows may look at their pages in the same minute.
static ONE: Mutex<()> = Mutex::const_new(());

/// Where a page read alone may go.
#[derive(Debug, Clone)]
pub(crate) struct Fence {
    /// The site of the page, without `www.`.
    pub site: String,
    /// Tests read from a server on this machine.
    pub allow_local: bool,
}

/// The site of `url`: its host without `www.`.
pub(super) fn site(url: &url::Url) -> String {
    let host = url.host_str().unwrap_or_default();
    host.strip_prefix("www.").unwrap_or(host).to_owned()
}

/// The addresses of `url`'s host, or why it must not be read.
pub(super) async fn public_addrs(
    url: &url::Url,
    allow_local: bool,
) -> std::result::Result<Vec<SocketAddr>, String> {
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
    if !allow_local && found.iter().any(|a| internal_ip(a.ip())) {
        return Err(words::FETCH_INTERNAL.to_owned());
    }
    Ok(found)
}

impl Fence {
    /// Whether the page may ask for `url`; `main` when it goes there itself.
    pub(crate) async fn check(&self, url: &str, main: bool) -> std::result::Result<(), String> {
        let Ok(url) = url::Url::parse(url) else {
            return Err(words::BAD_URL.to_owned());
        };
        // blank and inline pages reach no address
        if !matches!(url.scheme(), "http" | "https") {
            return Ok(());
        }
        if main && site(&url) != self.site {
            return Err(words::BAD_URL.to_owned());
        }
        public_addrs(&url, self.allow_local).await.map(drop)
    }
}

/// The page read by `inst`, in a new tab.
async fn read(
    inst: &Instance,
    gate: Arc<dyn Gate>,
    url: &str,
    fence: Fence,
) -> std::result::Result<String, String> {
    let home = fence.site.clone();
    let page = async {
        let deny = json!({ "behavior": "deny" });
        inst.cdp()
            .call("Browser.setDownloadBehavior", deny, None)
            .await?;
        let tab = inst.open_tab().await?;
        let page = Page::attach(inst.cdp().clone(), tab, gate).await?;
        let _ = page.state().fence.set(fence);
        Result::Ok(page)
    };
    let page = page.await.map_err(|e| crate::tool::model_text(&e))?;
    let got = shown(&page, url).await?;
    // the browser's own words about an address the fence refused, or a page it could not load, are not the page
    let there = url::Url::parse(&got.url).is_ok_and(|u| site(&u) == home);
    if there {
        Ok(got.text)
    } else {
        Err(words::fetch_redirect_blocked(&got.url, ""))
    }
}

/// The words the public page at `url` shows in a browser of its own; `None` when no browser starts here.
pub(super) async fn look(
    browser: &Browser,
    gate: Arc<dyn Gate>,
    url: &str,
    fence: Fence,
) -> Option<std::result::Result<String, String>> {
    let exe = browser.executable()?;
    let _one = ONE.lock().await;
    let dir = browser.alone_dir();
    // what a sudden end left behind
    clear(&dir).await;
    let inst = Instance::start(&exe, &dir).await.ok();
    let got = match inst {
        None => None,
        Some(inst) => {
            browser.watch_over(&inst);
            let got = read(&inst, gate, url, fence).await;
            inst.shutdown().await;
            Some(got)
        }
    };
    clear(&dir).await;
    got
}

async fn clear(dir: &Path) {
    let _ = tokio::fs::remove_dir_all(dir).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    // INV-watch-4
    #[tokio::test]
    async fn a_page_read_alone_stays_on_its_site_and_off_the_network_inside() {
        let fence = Fence {
            site: "1.1.1.1".into(),
            allow_local: false,
        };
        assert!(fence.check("https://1.1.1.1/a", true).await.is_ok());
        assert!(fence.check("about:blank", true).await.is_ok());
        assert!(fence.check("https://8.8.8.8/pic.png", false).await.is_ok());
        assert!(fence.check("https://8.8.8.8/", true).await.is_err());
        for inside in [
            "http://127.0.0.1:7700/api/bots",
            "http://10.0.0.25/",
            "http://192.168.1.1/",
            "http://[::1]/",
            "http://169.254.169.254/latest",
        ] {
            assert!(fence.check(inside, false).await.is_err(), "{inside}");
        }
        let www = url::Url::parse("https://www.shop.example/x").unwrap();
        assert_eq!(site(&www), "shop.example");
    }
}
