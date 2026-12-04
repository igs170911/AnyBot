//! What the tool shares between calls: the backend, the permission gate, each
//! Bot's table of numbers and who is using the screen, and the few things every
//! action does (look, wait for the picture to settle, ask the gate).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anybot_store::ViewCtx;
use anybot_tools::{Gate, GateCall, ToolContext, Verdict};
use serde_json::json;

use crate::backend::{App, Backend, Error, Shot, Status};
use crate::frame::fit;
use crate::redact;
use crate::table::{Delta, Table, View};
use crate::words;

/// How long a Bot that acted last keeps the screen from another conversation (FR-scr-13).
pub const LEASE: Duration = Duration::from_secs(120);
/// How long to wait for a picture to stop changing (FR-scr-5).
pub const SETTLE_MAX: Duration = Duration::from_secs(1);

struct Lease {
    bot: i64,
    thread: i64,
    at: Instant,
}

#[derive(Default)]
struct Shared {
    tables: Mutex<HashMap<i64, Table>>,
    lease: Mutex<Option<Lease>>,
    asks: AtomicU64,
}

/// The screen tool's state; cheap to clone.
#[derive(Clone)]
pub struct Screen {
    pub(crate) backend: Arc<dyn Backend>,
    gate: Arc<dyn Gate>,
    shared: Arc<Shared>,
    settle: Duration,
    lease: Duration,
}

/// One look at the screen, after covering what must be covered and numbering it.
pub(crate) struct Seen {
    pub shot: Shot,
    pub delta: Delta,
    pub view: View,
    /// Screen pixels to one pixel of the picture the model gets.
    pub scale: f64,
}

/// What the gate is told about an action on the screen (FR-scr-10).
pub(crate) struct Facts {
    /// The program, not the window title.
    pub app: String,
    pub title: String,
    /// The text on the button or field.
    pub text: String,
}

/// A backend failure as the sentence the model reads.
pub(crate) fn said(e: &Error) -> String {
    match e {
        Error::NotReady(n) => words::not_ready(n),
        Error::Failed(why) => words::failed(why),
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Screen {
    /// The tool's state over `backend`, asking `gate` before it acts.
    pub fn new(backend: Arc<dyn Backend>, gate: Arc<dyn Gate>) -> Self {
        Self {
            backend,
            gate,
            shared: Arc::default(),
            settle: Duration::from_millis(100),
            lease: LEASE,
        }
    }

    /// Wait this long between two looks while the picture settles (tests use none).
    #[must_use]
    pub fn with_settle(mut self, settle: Duration) -> Self {
        self.settle = settle;
        self
    }

    /// Keep the screen from another conversation for this long after the last action (tests use a short time).
    #[must_use]
    pub fn with_lease(mut self, lease: Duration) -> Self {
        self.lease = lease;
        self
    }

    /// The backend.
    pub fn backend(&self) -> &Arc<dyn Backend> {
        &self.backend
    }

    /// `Ok` when the backend works, else the reason as the model reads it.
    pub(crate) async fn ready(&self) -> Result<(), String> {
        match self.backend.status().await {
            Status::Ready => Ok(()),
            Status::NotReady(n) => Err(words::not_ready(&n)),
        }
    }

    pub(crate) async fn shot(&self) -> Result<Shot, String> {
        self.backend.shot().await.map_err(|e| said(&e))
    }

    pub(crate) async fn front(&self) -> Result<App, String> {
        self.backend.front().await.map_err(|e| said(&e))
    }

    async fn masking(ctx: &ToolContext) -> bool {
        let at = ViewCtx {
            bot: None,
            device: None,
        };
        match ctx.db.get_setting("screen.mask_sensitive", at).await {
            Ok((v, _)) => v.as_bool().unwrap_or(true),
            Err(_) => true,
        }
    }

    /// The covered, numbered look at a picture taken a moment ago.
    pub(crate) async fn see(&self, ctx: &ToolContext, mut shot: Shot) -> Seen {
        if Self::masking(ctx).await {
            redact::mask(&mut shot);
        }
        let (_, _, scale) = fit(shot.frame.w, shot.frame.h);
        let mut tables = lock(&self.shared.tables);
        let table = tables.entry(ctx.bot_id).or_default();
        let delta = table.update(&shot);
        Seen {
            shot,
            delta,
            view: table.view().clone(),
            scale,
        }
    }

    /// Look now.
    pub(crate) async fn look(&self, ctx: &ToolContext) -> Result<Seen, String> {
        let shot = self.shot().await?;
        Ok(self.see(ctx, shot).await)
    }

    /// The picture once it has stopped changing, for at most a second (FR-scr-5).
    pub(crate) async fn settled(&self) -> Result<Shot, String> {
        let end = Instant::now() + SETTLE_MAX;
        let mut prev = self.shot().await?;
        loop {
            tokio::time::sleep(self.settle).await;
            let cur = self.shot().await?;
            let same = cur.frame.fingerprint() == prev.frame.fingerprint();
            prev = cur;
            if same || Instant::now() >= end {
                return Ok(prev);
            }
        }
    }

    /// The program that was in front when this Bot last looked.
    pub(crate) fn last_front(&self, bot: i64) -> Option<App> {
        lock(&self.shared.tables)
            .get(&bot)
            .and_then(|t| t.front().cloned())
    }

    /// Ask the permission gate about one action on the screen, `kind` being `look` or `operate`.
    pub(crate) async fn ask(&self, ctx: &ToolContext, kind: &str, f: &Facts) -> Result<(), String> {
        let n = self.shared.asks.fetch_add(1, Ordering::Relaxed);
        let call = GateCall {
            bot_id: ctx.bot_id,
            thread_id: ctx.thread_id,
            turn_id: ctx.turn_id,
            step: ctx.step,
            call_id: format!("{}~scr{n}", ctx.call_id),
            tool: "computer".to_owned(),
            category: Some("screen".to_owned()),
            args: json!({
                "action": kind, "judged": true,
                "app": f.app, "title": f.title, "text": f.text,
            }),
            stop: ctx.stop.clone(),
        };
        match self.gate.check(&call).await {
            Verdict::Allow(_) => Ok(()),
            Verdict::Deny(why) => Err(words::blocked(&why)),
        }
    }

    /// Take the screen for this conversation, unless another one used it in the last two minutes (FR-scr-13, FR-thr-4).
    pub(crate) async fn claim(&self, ctx: &ToolContext) -> Result<(), String> {
        let holder = {
            let mut lease = lock(&self.shared.lease);
            let busy = lease
                .as_ref()
                .filter(|l| l.thread != ctx.thread_id && l.at.elapsed() < self.lease)
                .map(|l| l.bot);
            if busy.is_none() {
                *lease = Some(Lease {
                    bot: ctx.bot_id,
                    thread: ctx.thread_id,
                    at: Instant::now(),
                });
            }
            busy
        };
        let Some(bot) = holder else { return Ok(()) };
        let name = match ctx.db.get_bot(bot).await {
            Ok(Some(b)) => b.name,
            _ => bot.to_string(),
        };
        Err(words::in_use(&name))
    }
}

impl std::fmt::Debug for Screen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Screen")
    }
}
