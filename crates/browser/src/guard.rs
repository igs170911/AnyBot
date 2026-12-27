//! The guard in front of every request a tab makes (FR-br-11, NFR-br-5): cloud
//! metadata addresses and Docker ports are refused outright, and a navigation
//! of the page itself (a link, a redirect, back) is asked about at the
//! permission gate like `open`.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use anybot_tools::{Gate, GateCall, Verdict};
use serde_json::{Value, json};

use crate::page::Page;
use crate::words;

#[cfg(test)]
mod tests;

/// Host names of cloud metadata services.
const METADATA_HOSTS: &[&str] = &[
    "metadata.google.internal",
    "metadata.goog",
    "metadata.azure.com",
    "instance-data",
];
/// The Docker daemon's ports.
const DOCKER_PORTS: &[u16] = &[2375, 2376];

/// Whether `ip` is a metadata service address (link-local, the Alibaba and Oracle ones).
fn metadata_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.octets()[..2] == [169, 254]
                || v4 == Ipv4Addr::new(100, 100, 100, 200)
                || v4 == Ipv4Addr::new(192, 0, 0, 192)
        }
        IpAddr::V6(v6) => {
            v6 == Ipv6Addr::new(0xfd00, 0xec2, 0, 0, 0, 0, 0, 0x254)
                || v6
                    .to_ipv4_mapped()
                    .is_some_and(|v4| metadata_ip(IpAddr::V4(v4)))
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

/// Why an address is never opened, whatever the rules say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hard {
    /// Not a web address.
    Scheme,
    /// A cloud metadata service.
    Metadata,
    /// The Docker daemon's port.
    Port,
}

/// Which hard block `url` meets; `None` if the rules may decide.
pub(crate) fn hard_kind(url: &str) -> Option<Hard> {
    let lower = url.trim().to_lowercase();
    if lower == "about:blank" {
        return None;
    }
    let Ok(parsed) = url::Url::parse(url.trim()) else {
        return Some(Hard::Scheme);
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        // inline pages and downloads the page makes itself carry no address to reach
        return (!matches!(parsed.scheme(), "data" | "blob")).then_some(Hard::Scheme);
    }
    let host = parsed
        .host_str()
        .unwrap_or_default()
        .trim_matches(['[', ']'])
        .to_lowercase();
    let is_meta = METADATA_HOSTS.contains(&host.as_str())
        || host.parse::<IpAddr>().is_ok_and(metadata_ip)
        // 0xA9FEA9FE and the like: the URL parser turns these into dotted form already
        || host.ends_with(".metadata.google.internal");
    if is_meta {
        return Some(Hard::Metadata);
    }
    parsed
        .port()
        .is_some_and(|p| DOCKER_PORTS.contains(&p))
        .then_some(Hard::Port)
}

/// Why `url` must never be opened, whatever the rules say; `None` if the rules may decide.
pub fn hard_block(url: &str) -> Option<String> {
    Some(match hard_kind(url)? {
        Hard::Scheme => words::blocked_scheme(url),
        Hard::Metadata => words::blocked_metadata(url),
        Hard::Port => words::blocked_port(url),
    })
}

/// A navigation of the page itself: ask the gate as `browser open <domain>`.
pub(crate) async fn ask_gate(
    page: &Page,
    gate: &Arc<dyn Gate>,
    tool: &str,
    args: Value,
) -> Result<(), String> {
    let category = (tool == "browser").then_some("browser");
    ask_gate_in(page, gate, tool, category, args).await
}

/// Ask the gate about `args` as a call of `tool` in `category` (a fill from
/// the vault is the `secret` category, FR-sec-13).
pub(crate) async fn ask_gate_in(
    page: &Page,
    gate: &Arc<dyn Gate>,
    tool: &str,
    category: Option<&str>,
    args: Value,
) -> Result<(), String> {
    let Some(call) = call_of(page, tool, category, args) else {
        return Err(words::NAV_NO_CONTEXT.to_owned());
    };
    match gate.check(&call).await {
        Verdict::Allow(_) => Ok(()),
        Verdict::Deny(why) => Err(why),
    }
}

/// `args` as a call of `tool` by whoever this tab works for; `None` when nobody is known.
pub(crate) fn call_of(
    page: &Page,
    tool: &str,
    category: Option<&str>,
    args: Value,
) -> Option<GateCall> {
    let c = page.state().caller()?;
    let n = page.state().next_nav();
    Some(GateCall {
        bot_id: c.bot_id,
        thread_id: c.thread_id,
        turn_id: c.turn_id,
        step: c.step,
        call_id: format!("{}~nav{n}", c.call_id),
        tool: tool.to_owned(),
        category: category.map(str::to_owned),
        args,
        stop: c.stop,
    })
}

/// Decide on one paused request; `Err` carries the reason it is refused.
pub(crate) async fn judge(
    page: &Page,
    gate: &Arc<dyn Gate>,
    url: &str,
    resource: &str,
    frame: &str,
) -> Result<(), String> {
    if let Some(why) = hard_block(url) {
        return Err(why);
    }
    let main_page = resource == "Document" && frame == page.tab.target_id;
    if let Some(fence) = page.state().fence.get() {
        return fence.check(url, main_page).await;
    }
    // a link the person clicked while driving is their own act: only the hard blocks apply
    if !main_page
        || url == "about:blank"
        || page.state().used_once(url)
        || page.state().person_is_driving()
        || page.is_persons()
    {
        return Ok(());
    }
    ask_open(page, gate, url).await
}

/// Ask the gate about opening `url` in the page itself, the way the Bot's own `open` is asked.
pub(crate) async fn ask_open(page: &Page, gate: &Arc<dyn Gate>, url: &str) -> Result<(), String> {
    ask_open_why(page, gate, url)
        .await
        .map_err(|why| words::blocked_by_gate(url, &why))
}

/// Like [`ask_open`], with the gate's own reason when it says no.
pub(crate) async fn ask_open_why(
    page: &Page,
    gate: &Arc<dyn Gate>,
    url: &str,
) -> Result<(), String> {
    page.state().pending().fetch_add(1, Ordering::Relaxed);
    let verdict = ask_gate(
        page,
        gate,
        "browser",
        json!({ "action": "open", "url": url }),
    )
    .await;
    page.state().pending().fetch_sub(1, Ordering::Relaxed);
    verdict
}

/// One `Fetch.requestPaused` event: let the request through or fail it.
pub(crate) async fn on_paused(page: Page, gate: Arc<dyn Gate>, params: Value) {
    let text = |p: &str| {
        params
            .pointer(p)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let (id, url) = (text("/requestId"), text("/request/url"));
    let verdict = judge(
        &page,
        &gate,
        &url,
        &text("/resourceType"),
        &text("/frameId"),
    )
    .await;
    let reply = match verdict {
        Ok(()) => {
            page.cmd("Fetch.continueRequest", json!({ "requestId": id }))
                .await
        }
        Err(why) => {
            page.state().note_blocked(why);
            let fail = json!({ "requestId": id, "errorReason": "BlockedByClient" });
            page.cmd("Fetch.failRequest", fail).await
        }
    };
    // the tab may have closed while the gate waited
    let _ = reply;
}

impl Page {
    /// Ask the permission gate about a step on the page now: `action` (`click`,
    /// `type`) on the button or field called `text` (FR-br-12).
    pub async fn ask(&self, action: &str, text: &str) -> std::result::Result<(), String> {
        let (url, _) = self.url_title().await;
        let args = json!({ "action": action, "url": url, "text": text });
        ask_gate(self, &self.gate, "browser", args).await
    }

    /// Ask the gate whether the secret `id` of `kind` may be filled in at `url`,
    /// the tab's own address; `listed` is whether a login lists that site (FR-sec-13 to 15).
    pub async fn ask_fill(
        &self,
        id: i64,
        kind: &str,
        listed: bool,
        url: &str,
    ) -> std::result::Result<(), String> {
        let args =
            json!({ "action": "fill", "url": url, "secret": id, "kind": kind, "listed": listed });
        ask_gate_in(self, &self.gate, "browser", Some("secret"), args).await
    }

    /// Ask the gate whether the file at `path` (already a real path) may be read, as `read_file` is asked.
    pub async fn ask_file(&self, path: &str) -> std::result::Result<(), String> {
        ask_gate(self, &self.gate, "read_file", json!({ "path": path })).await
    }

    /// Check a navigation of this tab that the tool starts itself (back): the
    /// hard blocks and the gate, as for any other navigation.
    pub async fn check_nav(&self, url: &str) -> std::result::Result<(), String> {
        judge(self, &self.gate, url, "Document", &self.tab.target_id).await?;
        self.state.allow_once(url);
        Ok(())
    }
}
