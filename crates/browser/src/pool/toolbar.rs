//! What the person does with the toolbar of the live view (#526): back, forward, reload, a typed
//! address, switching and closing the tabs of the conversation. It rides on the same line as the mouse.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::act::normalize;
use crate::error::{Error, Result};
use crate::guard;
use crate::page::Page;

use super::{Browser, Entry};

/// How long a typed address is waited for: the live view shows the rest as it loads.
const LOAD_WAIT: Duration = Duration::from_millis(300);

/// Why the address the person typed was not opened, for the live view to tell them (#532): a code and
/// its parameters (`@i18n:{"code":…,"params":…}`), which the page puts in their language.
fn refusal(code: &str, url: &str, why: Option<&str>) -> String {
    let mut params = json!({ "url": url });
    if let Some(why) = why {
        params["why"] = json!(why);
    }
    format!("@i18n:{}", json!({ "code": code, "params": params }))
}

impl Page {
    /// A URL the person typed in the address bar: the same question as the Bot's own `open`, asked
    /// even while the person drives (only a link they click is theirs without asking). `Err` is
    /// why it is not opened, as `refusal` words it.
    pub async fn check_typed(&self, url: &str) -> std::result::Result<(), String> {
        if let Some(hard) = guard::hard_kind(url) {
            let code = match hard {
                guard::Hard::Scheme => "browser_url_bad",
                guard::Hard::Metadata => "browser_url_metadata",
                guard::Hard::Port => "browser_url_port",
            };
            return Err(refusal(code, url, None));
        }
        if self.is_persons() {
            if self.ruled_out(url).await {
                return Err(refusal("browser_url_rule", url, None));
            }
            self.state.allow_once(url);
            return Ok(());
        }
        guard::ask_open_why(self, &self.gate, url)
            .await
            .map_err(|why| refusal("browser_url_denied", url, Some(&why)))?;
        self.state.allow_once(url);
        Ok(())
    }

    /// One step through the history: `by` is -1 (back) or 1 (forward). Nothing there is not an error.
    async fn step_history(&self, by: i64) -> Result<()> {
        let hist = self.cmd("Page.getNavigationHistory", json!({})).await?;
        let at = hist
            .get("currentIndex")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let entry = hist
            .get("entries")
            .and_then(Value::as_array)
            .and_then(|e| e.get(usize::try_from(at + by).ok()?));
        let Some(id) = entry.and_then(|e| e.get("id")).and_then(Value::as_i64) else {
            return Ok(());
        };
        self.cmd("Page.navigateToHistoryEntry", json!({ "entryId": id }))
            .await
            .map(|_| ())
    }

    /// The address the person typed: opened, or `Ok(Err(why))` when it is refused.
    async fn go_typed(&self, raw: &str) -> Result<std::result::Result<(), String>> {
        let Some(url) = normalize(raw) else {
            return Ok(Err(refusal("browser_url_bad", raw.trim(), None)));
        };
        if let Err(why) = self.check_typed(&url).await {
            return Ok(Err(why));
        }
        self.state().touched_by_person();
        self.navigate(&url, LOAD_WAIT).await.map(|_| Ok(()))
    }

    /// The `nav` input: `op` is `back`, `forward`, `reload` or `go` (with `url`).
    pub(crate) async fn navigate_by_person(&self, v: &Value) -> Result<()> {
        let op = v.get("op").and_then(Value::as_str).unwrap_or_default();
        if op == "go" {
            let raw = v.get("url").and_then(Value::as_str).unwrap_or_default();
            return match self.go_typed(raw).await? {
                Ok(()) => Ok(()),
                Err(why) => Err(Error::Refused(why)),
            };
        }
        // the page the person goes back to was theirs to see; the hard blocks still apply to it
        self.state().touched_by_person();
        match op {
            "back" => self.step_history(-1).await,
            "forward" => self.step_history(1).await,
            "reload" => self.cmd("Page.reload", json!({})).await.map(|_| ()),
            other => Err(Error::Other(format!("unknown nav {other}"))),
        }
    }
}

impl Browser {
    /// The person's input in the live view of `thread`: the mouse and keyboard, or the toolbar.
    pub async fn input(&self, thread: i64, v: &Value) -> Result<()> {
        let kind = v.get("type").and_then(Value::as_str).unwrap_or_default();
        if kind == "tab" {
            let id = v.get("id").and_then(Value::as_str).unwrap_or_default();
            let close = v.get("op").and_then(Value::as_str) == Some("close");
            return self.person_tab(thread, id, close).await;
        }
        let page = self.live_page(thread).await.ok_or(Error::NoTab)?;
        if kind != "nav" {
            return crate::input::send_input(&page, v).await;
        }
        let done = page.navigate_by_person(v).await;
        // the live view says why a typed address was not opened, until the person steers again
        self.set_refused(
            thread,
            match &done {
                Err(Error::Refused(why)) => Some(why.clone()),
                _ => None,
            },
        );
        done
    }

    fn set_refused(&self, thread: i64, why: Option<String>) {
        if let Ok(mut r) = self.inner.refused.lock() {
            match why {
                Some(w) => r.insert(thread, w),
                None => r.remove(&thread),
            };
        }
    }

    /// Why the address the person typed last in `thread`'s live view was not opened, if it was not.
    pub(crate) fn refused(&self, thread: i64) -> Option<String> {
        self.inner.refused.lock().ok()?.get(&thread).cloned()
    }

    /// The tabs of the conversation as the toolbar lists them: `id`, `title`, `url`, and which one is shown.
    pub async fn thread_tabs(&self, thread: i64) -> Value {
        let (pages, shown) = self.pages_of_thread(thread).await;
        let Some(first) = pages.first() else {
            return json!([]);
        };
        let named = first.cdp.call("Target.getTargets", json!({}), None).await;
        let infos = named
            .ok()
            .and_then(|v| v.get("targetInfos").cloned())
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let list: Vec<Value> = pages
            .iter()
            .map(|p| {
                let id = &p.tab.target_id;
                let info = infos
                    .iter()
                    .find(|i| i.get("targetId").and_then(Value::as_str) == Some(id));
                let text = |k: &str| info.and_then(|i| i.get(k)).cloned().unwrap_or(json!(""));
                json!({ "id": id, "title": text("title"), "url": text("url"), "current": shown.as_ref() == Some(id) })
            })
            .collect();
        Value::Array(list)
    }

    /// The pages of the conversation in the order they were opened, and the one shown.
    async fn pages_of_thread(&self, thread: i64) -> (Vec<Page>, Option<String>) {
        let all = self.inner.running.lock().await;
        let mine: Vec<&Entry> = all
            .values()
            .flat_map(|r| r.tabs.iter())
            .filter(|e| e.owner.thread_id == thread)
            .collect();
        let shown = mine
            .iter()
            .max_by_key(|e| (e.owner.turn_id, e.last_used))
            .map(|e| e.page.tab.target_id.clone());
        (mine.iter().map(|e| e.page.clone()).collect(), shown)
    }

    /// Show tab `id` (the Bot's next step works in it too), or close it.
    async fn person_tab(&self, thread: i64, id: &str, close: bool) -> Result<()> {
        let mut all = self.inner.running.lock().await;
        for run in all.values_mut() {
            let Some(i) = run
                .tabs
                .iter()
                .position(|e| e.owner.thread_id == thread && e.page.tab.target_id == id)
            else {
                continue;
            };
            if close {
                let gone = run.tabs.remove(i);
                run.inst.close_tab(&gone.page.tab.target_id).await;
            } else {
                run.tabs[i].last_used = Instant::now();
            }
            return Ok(());
        }
        Err(Error::NoTab)
    }
}
