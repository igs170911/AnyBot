//! One tab as the tools drive it: the DevTools session, what the page is
//! doing (dialogs, requests, navigations waiting for the gate) and the
//! commands every action builds on.

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use anybot_tools::{Gate, ToolContext};
use serde_json::{Value, json};
use tokio::sync::watch;

use crate::cdp::{Cdp, Event};
use crate::error::{Error, Result};
use crate::fetch::Fence;
use crate::guard;
use crate::instance::Tab;

pub(crate) const COMMON: &str = include_str!("js/common.js");

/// How long after the last sign of activity a page counts as settled.
/// How long after the person's last input a navigation still counts as theirs.
const PERSON_WINDOW: Duration = Duration::from_secs(10);

const QUIET: Duration = Duration::from_millis(400);
/// What a step waits before it looks, so a click that navigates has started to.
const START_WAIT: Duration = Duration::from_millis(250);
/// The longest a script may run.
const SCRIPT_MAX: Duration = Duration::from_secs(15);

/// `url` without its `#fragment`, which the browser does not send.
fn without_fragment(url: &str) -> String {
    url.split_once('#').map_or(url, |(u, _)| u).to_owned()
}

/// A JavaScript dialog the page has open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogInfo {
    /// `alert`, `confirm`, `prompt` or `beforeunload`.
    pub kind: String,
    /// What it says.
    pub message: String,
}

/// Who is calling now, for the permission checks the page makes by itself.
#[derive(Debug, Clone)]
pub struct Caller {
    pub bot_id: i64,
    pub thread_id: i64,
    pub turn_id: i64,
    pub step: u32,
    pub call_id: String,
    pub stop: watch::Receiver<bool>,
}

/// What is known about a tab besides the browser's own state.
#[derive(Debug)]
pub struct PageState {
    caller: Mutex<Option<Caller>>,
    dialog: watch::Sender<Option<DialogInfo>>,
    inflight: AtomicI64,
    pending_nav: AtomicUsize,
    nav_count: AtomicU64,
    last_event: Mutex<Instant>,
    blocked: Mutex<Vec<String>>,
    allowed_once: Mutex<Vec<String>>,
    secret_filled: AtomicBool,
    profile: AtomicI64,
    human: Mutex<Option<Instant>>,
    /// Once set, no request of this tab goes past it, and no gate is asked.
    pub(crate) fence: OnceLock<Fence>,
}

impl PageState {
    /// The turn that opened this tab is over: what the page does from now on is of `turn`.
    pub(crate) fn leave_turn(&self, turn: i64) {
        if let Ok(mut c) = self.caller.lock()
            && let Some(c) = c.as_mut()
        {
            c.turn_id = turn;
        }
    }

    /// The person just clicked or typed in this tab (it is theirs to steer, FR-br-14).
    pub(crate) fn touched_by_person(&self) {
        if let Ok(mut h) = self.human.lock() {
            *h = Some(Instant::now());
        }
    }

    /// Whether a request that starts now comes from the person's own click, not the Bot's step.
    pub(crate) fn person_is_driving(&self) -> bool {
        self.human
            .lock()
            .ok()
            .and_then(|h| *h)
            .is_some_and(|t| t.elapsed() < PERSON_WINDOW)
    }

    fn new() -> Self {
        Self {
            caller: Mutex::new(None),
            dialog: watch::channel(None).0,
            inflight: AtomicI64::new(0),
            pending_nav: AtomicUsize::new(0),
            nav_count: AtomicU64::new(0),
            last_event: Mutex::new(Instant::now()),
            blocked: Mutex::default(),
            allowed_once: Mutex::default(),
            secret_filled: AtomicBool::new(false),
            profile: AtomicI64::new(0),
            human: Mutex::new(None),
            fence: OnceLock::new(),
        }
    }

    pub(crate) fn set_profile(&self, id: i64) {
        self.profile.store(id, Ordering::Relaxed);
    }

    /// The profile this tab belongs to (0 until it is set).
    pub fn profile_id(&self) -> i64 {
        self.profile.load(Ordering::Relaxed)
    }

    pub(crate) fn caller(&self) -> Option<Caller> {
        self.caller.lock().ok().and_then(|c| c.clone())
    }

    pub(crate) fn next_nav(&self) -> u64 {
        self.nav_count.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub(crate) fn pending(&self) -> &AtomicUsize {
        &self.pending_nav
    }

    pub(crate) fn note_blocked(&self, why: String) {
        if let Ok(mut b) = self.blocked.lock() {
            b.push(why);
        }
    }

    /// The reasons navigations were refused since the last call.
    pub fn take_blocked(&self) -> Vec<String> {
        self.blocked
            .lock()
            .map(|mut b| std::mem::take(&mut *b))
            .unwrap_or_default()
    }

    /// The next navigation to exactly `url` was already allowed with the call itself.
    pub(crate) fn allow_once(&self, url: &str) {
        if let Ok(mut a) = self.allowed_once.lock() {
            a.push(without_fragment(url));
        }
    }

    pub(crate) fn used_once(&self, url: &str) -> bool {
        self.allowed_once.lock().is_ok_and(|mut a| {
            let url = without_fragment(url);
            a.iter().position(|u| *u == url).is_some_and(|i| {
                a.remove(i);
                true
            })
        })
    }

    /// A saved secret was typed into this tab: from now on it takes no `eval` (FR-sec-17).
    pub(crate) fn mark_secret(&self) {
        self.secret_filled.store(true, Ordering::Relaxed);
    }

    /// Whether a saved secret was ever typed into this tab.
    pub fn has_secret(&self) -> bool {
        self.secret_filled.load(Ordering::Relaxed)
    }

    fn touch(&self) {
        if let Ok(mut t) = self.last_event.lock() {
            *t = Instant::now();
        }
    }

    fn quiet_for(&self) -> Duration {
        self.last_event
            .lock()
            .map_or(Duration::ZERO, |t| t.elapsed())
    }

    /// The dialog the page has open, if any.
    pub fn dialog(&self) -> Option<DialogInfo> {
        self.dialog.borrow().clone()
    }

    fn on_event(&self, ev: &Event) {
        match ev.method.as_str() {
            "Network.requestWillBeSent" => {
                if ev.params.get("redirectResponse").is_none() {
                    self.inflight.fetch_add(1, Ordering::Relaxed);
                }
                self.touch();
            }
            "Network.loadingFinished" | "Network.loadingFailed" => {
                if self.inflight.fetch_sub(1, Ordering::Relaxed) <= 0 {
                    self.inflight.store(0, Ordering::Relaxed);
                }
                self.touch();
            }
            "Page.frameNavigated" | "Page.loadEventFired" | "Page.domContentEventFired" => {
                self.touch();
            }
            "Page.javascriptDialogOpening" => {
                let text = |k: &str| {
                    ev.params
                        .get(k)
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned()
                };
                self.dialog.send_replace(Some(DialogInfo {
                    kind: text("type"),
                    message: text("message"),
                }));
            }
            "Page.javascriptDialogClosed" => {
                self.dialog.send_replace(None);
                self.touch();
            }
            _ => {}
        }
    }
}

/// A tab that tools can act on. Cheap to clone.
#[derive(Clone)]
pub struct Page {
    pub(crate) cdp: Cdp,
    pub(crate) gate: Arc<dyn Gate>,
    /// The tab.
    pub tab: Tab,
    pub(crate) state: Arc<PageState>,
}

impl std::fmt::Debug for Page {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Page").field("tab", &self.tab).finish()
    }
}

impl Page {
    /// Attach to `tab`: turn on the events we need and put the navigation guard in front of it.
    pub async fn attach(cdp: Cdp, tab: Tab, gate: Arc<dyn Gate>) -> Result<Self> {
        Self::attach_from(cdp, tab, gate, None).await
    }

    /// Like `attach`, for a page that `opener` opened: it starts as the opener's (its first request is asked of the gate as the opener's turn).
    pub(crate) async fn attach_from(
        cdp: Cdp,
        tab: Tab,
        gate: Arc<dyn Gate>,
        opener: Option<&Page>,
    ) -> Result<Self> {
        let state = Arc::new(PageState::new());
        let page = Self {
            cdp,
            gate: gate.clone(),
            tab,
            state,
        };
        if let Some(opener) = opener {
            page.inherit_from(opener);
        }
        let mut events = page.cdp.subscribe();
        let (p, session, target) = (
            page.clone(),
            page.tab.session.clone(),
            page.tab.target_id.clone(),
        );
        tokio::spawn(async move {
            while let Ok(ev) = events.recv().await {
                if ev.method == "Target.targetDestroyed"
                    && ev.params.get("targetId").and_then(Value::as_str) == Some(&target)
                {
                    break;
                }
                if ev.session.as_deref() != Some(&session) {
                    continue;
                }
                p.state.on_event(&ev);
                if ev.method == "Fetch.requestPaused" {
                    tokio::spawn(guard::on_paused(p.clone(), gate.clone(), ev.params));
                }
            }
        });
        // A page the browser holds at its start answers only once it runs, so all of this is sent
        // together: the guard goes first and the release last, and the browser takes them in order.
        let guard_on = json!({ "patterns": [{ "urlPattern": "*", "requestStage": "Request" }] });
        let view = json!({ "width": 1280, "height": 800, "deviceScaleFactor": 1, "mobile": false });
        let (fetch, enable, network, size, run) = tokio::join!(
            page.cmd("Fetch.enable", guard_on),
            page.cmd("Page.enable", json!({})),
            page.cmd("Network.enable", json!({})),
            page.cmd("Emulation.setDeviceMetricsOverride", view),
            page.cmd("Runtime.runIfWaitingForDebugger", json!({})),
        );
        for done in [fetch, enable, network, size, run] {
            done?;
        }
        Ok(page)
    }

    /// A page that `opener` opened is the same turn's work and the same person's hands.
    pub(crate) fn inherit_from(&self, opener: &Page) {
        if let Some(c) = opener.state.caller()
            && let Ok(mut mine) = self.state.caller.lock()
        {
            *mine = Some(c);
        }
        self.state.set_profile(opener.state.profile_id());
        if opener.state.person_is_driving() {
            self.state.touched_by_person();
        }
    }

    /// Run `body` (the statements of a function that takes `opts` and uses the
    /// helpers `AB` of `js/common.js`) in the page and return what it returns.
    pub(crate) async fn script(&self, body: &str, opts: &Value) -> Result<Value> {
        self.evaluate(&format!(
            "(function(opts){{var AB={COMMON};\n{body}\n}})({opts})"
        ))
        .await
    }

    /// Say who is calling, so a navigation the page makes is asked about under this call.
    pub fn set_caller(&self, ctx: &ToolContext) {
        if let Ok(mut c) = self.state.caller.lock() {
            *c = Some(Caller {
                bot_id: ctx.bot_id,
                thread_id: ctx.thread_id,
                turn_id: ctx.turn_id,
                step: ctx.step,
                call_id: ctx.call_id.clone(),
                stop: ctx.stop.clone(),
            });
        }
    }

    /// Ask the permission gate about a step on the page now: `action` (`click`,
    /// `type`) on the button or field called `text` (FR-br-12).
    pub async fn ask(&self, action: &str, text: &str) -> std::result::Result<(), String> {
        let (url, _) = self.url_title().await;
        let args = json!({ "action": action, "url": url, "text": text });
        guard::ask_gate(self, &self.gate, "browser", args).await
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
        guard::ask_gate_in(self, &self.gate, "browser", Some("secret"), args).await
    }

    /// Ask the gate whether the file at `path` (already a real path) may be read, as `read_file` is asked.
    pub async fn ask_file(&self, path: &str) -> std::result::Result<(), String> {
        guard::ask_gate(self, &self.gate, "read_file", json!({ "path": path })).await
    }

    /// Check a navigation of this tab that the tool starts itself (back): the
    /// hard blocks and the gate, as for any other navigation.
    pub async fn check_nav(&self, url: &str) -> std::result::Result<(), String> {
        guard::judge(self, &self.gate, url, "Document", &self.tab.target_id).await?;
        self.state.allow_once(url);
        Ok(())
    }

    /// What the page is doing, for the tools.
    pub fn state(&self) -> &PageState {
        &self.state
    }

    /// A command to this tab.
    pub async fn cmd(&self, method: &str, params: Value) -> Result<Value> {
        self.cdp.call(method, params, Some(&self.tab.session)).await
    }

    /// An input command (mouse, key). A dialog the step opens may keep the
    /// command from answering, so it also ends when a dialog shows up.
    pub async fn input(&self, method: &str, params: Value) -> Result<()> {
        let mut dialog = self.state.dialog.subscribe();
        tokio::select! {
            r = self.cmd(method, params) => r.map(|_| ()),
            _ = dialog.wait_for(Option::is_some) => Ok(()),
        }
    }

    /// Run `expr` in the page and return its value. A dialog the page opens
    /// stops it (the script cannot finish until the dialog is answered).
    pub async fn evaluate(&self, expr: &str) -> Result<Value> {
        self.evaluate_as(expr, false).await
    }

    /// Like [`Page::evaluate`], and with `read_only` the browser refuses a
    /// script that would change anything on the page.
    pub async fn evaluate_as(&self, expr: &str, read_only: bool) -> Result<Value> {
        if self.state.dialog().is_some() {
            return Err(Error::Dialog);
        }
        let mut params =
            json!({ "expression": expr, "returnByValue": true, "awaitPromise": !read_only });
        if read_only {
            params["throwOnSideEffect"] = json!(true);
        }
        let mut dialog = self.state.dialog.subscribe();
        let call = self.cmd("Runtime.evaluate", params);
        let got = tokio::select! {
            r = tokio::time::timeout(SCRIPT_MAX, call) => {
                r.map_err(|_| Error::Timeout("script".into()))??
            }
            _ = dialog.wait_for(Option::is_some) => return Err(Error::Dialog),
        };
        if let Some(ex) = got.get("exceptionDetails") {
            let text = ex
                .pointer("/exception/description")
                .or_else(|| ex.get("text"))
                .and_then(Value::as_str)
                .unwrap_or("script error");
            return Err(Error::Other(text.to_owned()));
        }
        Ok(got.pointer("/result/value").cloned().unwrap_or(Value::Null))
    }

    /// The page's address and title now.
    pub async fn url_title(&self) -> (String, String) {
        let v = self
            .evaluate("[location.href, document.title]")
            .await
            .unwrap_or(Value::Null);
        let s = |i: usize| v.get(i).and_then(Value::as_str).unwrap_or("").to_owned();
        (s(0), s(1))
    }

    /// Go to `url` (already checked by the caller) and wait up to `wait` for it to load.
    /// Returns whether it finished loading in time.
    pub async fn navigate(&self, url: &str, wait: Duration) -> Result<bool> {
        let mut events = self.cdp.subscribe();
        self.state.allow_once(url);
        let r = self.cmd("Page.navigate", json!({ "url": url })).await?;
        if let Some(err) = r.get("errorText").and_then(Value::as_str) {
            if !self.state.take_blocked().is_empty() || err.contains("BLOCKED_BY_CLIENT") {
                return Err(Error::Blocked);
            }
            return Err(Error::Other(err.to_owned()));
        }
        let session = self.tab.session.clone();
        let loaded = async {
            while let Ok(ev) = events.recv().await {
                if ev.session.as_deref() == Some(&session) && ev.method == "Page.loadEventFired" {
                    return true;
                }
            }
            false
        };
        Ok(tokio::time::timeout(wait, loaded).await.unwrap_or(false))
    }

    /// Wait for the page to be quiet: no requests, no navigation waiting for
    /// the gate, nothing new for a moment. At most `max` (a navigation that
    /// waits for the user's decision is waited for as long as it takes).
    pub async fn settle(&self, max: Duration) {
        tokio::time::sleep(START_WAIT).await;
        let end = Instant::now() + max;
        loop {
            let asking = self.state.pending_nav.load(Ordering::Relaxed) > 0;
            let busy = self.state.inflight.load(Ordering::Relaxed) > 0;
            let calm = self.state.quiet_for() >= QUIET;
            if self.state.dialog().is_some() || (!asking && !busy && calm) {
                return;
            }
            if !asking && Instant::now() >= end {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}
