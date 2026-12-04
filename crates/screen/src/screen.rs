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

/// How long to wait for a picture to stop changing (FR-scr-5).
pub const SETTLE_MAX: Duration = Duration::from_secs(1);

/// How long "the backend works" is believed without asking again (#533: asking costs a driver call per action).
const READY_FOR: Duration = Duration::from_secs(5);
/// How long the screen may look the same before its numbered elements are read again.
const SEEN_FOR: Duration = Duration::from_secs(30);

/// The last full look and the quick picture taken just before it: when the quick picture is the same again, so is
/// everything the full look found (#533).
struct Looked {
    glance: u64,
    shot: Shot,
    at: Instant,
}

#[derive(Default)]
struct Shared {
    tables: Mutex<HashMap<i64, Table>>,
    asks: AtomicU64,
    ready_until: Mutex<Option<Instant>>,
    looked: Mutex<Option<Looked>>,
}

/// The screen tool's state; cheap to clone.
#[derive(Clone)]
pub struct Screen {
    pub(crate) backend: Arc<dyn Backend>,
    gate: Arc<dyn Gate>,
    shared: Arc<Shared>,
    settle: Duration,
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
        }
    }

    /// Wait this long between two looks while the picture settles (tests use none).
    #[must_use]
    pub fn with_settle(mut self, settle: Duration) -> Self {
        self.settle = settle;
        self
    }

    /// Keep the screen from another conversation for this long after the last action (tests use a short time).
    /// The backend.
    pub fn backend(&self) -> &Arc<dyn Backend> {
        &self.backend
    }

    /// `Ok` when the backend works, else the reason as the model reads it.
    pub(crate) async fn ready(&self) -> Result<(), String> {
        if lock(&self.shared.ready_until).is_some_and(|t| t > Instant::now()) {
            return Ok(());
        }
        match self.backend.status().await {
            Status::Ready => {
                *lock(&self.shared.ready_until) = Some(Instant::now() + READY_FOR);
                Ok(())
            }
            Status::NotReady(n) => {
                *lock(&self.shared.ready_until) = None;
                Err(words::not_ready(&n))
            }
        }
    }

    /// The quick picture: only the pixels, as cheap as the backend can give them.
    async fn glance(&self) -> Result<u64, String> {
        let frame = self.backend.live().await.map_err(|e| said(&e))?;
        Ok(frame.fingerprint())
    }

    /// The screen as it is now, with its elements. When the pixels are the same as at the last full look, that look is
    /// still true and is not made again (#533: one look per action, not three).
    pub(crate) async fn shot(&self) -> Result<Shot, String> {
        let glance = self.glance().await.ok();
        let same = glance.and_then(|g| {
            let looked = lock(&self.shared.looked);
            let l = looked.as_ref()?;
            (l.glance == g && l.at.elapsed() < SEEN_FOR).then(|| l.shot.clone())
        });
        if let Some(mut shot) = same {
            // the program in front can change without a pixel changing
            if let Ok(front) = self.backend.front().await {
                shot.front = front;
            }
            return Ok(shot);
        }
        let shot = self.backend.shot().await.map_err(|e| said(&e))?;
        *lock(&self.shared.looked) = Some(Looked {
            glance: shot.frame.fingerprint(),
            shot: shot.clone(),
            at: Instant::now(),
        });
        Ok(shot)
    }

    /// The look once the picture has stopped changing, for at most a second (FR-scr-5). The quick pictures are compared
    /// first, because they cost almost nothing; the elements are read once after that, which takes longer than a
    /// pause, and a quick picture afterwards that is the one the look was made of says nothing moved meanwhile (#533).
    pub(crate) async fn settled(&self) -> Result<Shot, String> {
        let end = Instant::now() + SETTLE_MAX;
        // what an action does shows a moment later: the first picture is not taken at once
        tokio::time::sleep(self.settle).await;
        loop {
            let mut prev = self.glance().await?;
            while Instant::now() < end {
                tokio::time::sleep(self.settle).await;
                let cur = self.glance().await?;
                let same = cur == prev;
                prev = cur;
                if same {
                    break;
                }
            }
            let shot = self.shot().await?;
            if prev == shot.frame.fingerprint() || Instant::now() >= end {
                return Ok(shot);
            }
        }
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

    /// How long a program may take to catch up with typed text before the screen is looked at: the keys are sent faster
    /// than a page handles them, and its title and fields follow a moment later (#533). Nothing for other actions.
    pub(crate) fn typing_wait(&self, args: &serde_json::Value) -> Duration {
        let chars = args
            .get("text")
            .and_then(serde_json::Value::as_str)
            .map_or(0, |t| t.chars().count());
        let chars = u32::try_from(chars).unwrap_or(u32::MAX);
        (self.settle * chars / 20).min(self.settle * 6)
    }

    /// The program that was in front when this Bot last looked.
    pub(crate) fn last_front(&self, bot: i64) -> Option<App> {
        lock(&self.shared.tables)
            .get(&bot)
            .and_then(|t| t.front().cloned())
    }

    /// Ask the permission gate about one action on the screen, `kind` being `look` or `operate`.
    /// Ask the gate whether the Bot may read the file `path`, the way the read tool is asked.
    pub(crate) async fn ask_read(&self, ctx: &ToolContext, path: &str) -> Result<(), String> {
        let n = self.shared.asks.fetch_add(1, Ordering::Relaxed);
        let call = GateCall {
            bot_id: ctx.bot_id,
            thread_id: ctx.thread_id,
            turn_id: ctx.turn_id,
            step: ctx.step,
            call_id: format!("{}~scr{n}", ctx.call_id),
            tool: "read_file".to_owned(),
            category: None,
            args: json!({ "path": path }),
            stop: ctx.stop.clone(),
        };
        match self.gate.check(&call).await {
            Verdict::Allow(_) => Ok(()),
            Verdict::Deny(why) => Err(words::blocked(&why)),
        }
    }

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
}

impl std::fmt::Debug for Screen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Screen")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FakeScreen;
    use anybot_tools::test_support::AllowAll;

    #[test]
    fn typed_text_is_given_time_to_catch_up_in_proportion_and_other_actions_none() {
        let s = Screen::new(Arc::new(FakeScreen::demo()), Arc::new(AllowAll))
            .with_settle(Duration::from_millis(100));
        let wait = |text: &str| s.typing_wait(&json!({"action": "type", "text": text}));
        assert_eq!(wait(""), Duration::ZERO);
        assert_eq!(wait(&"x".repeat(20)), Duration::from_millis(100));
        assert_eq!(wait(&"x".repeat(1000)), Duration::from_millis(600));
        assert_eq!(s.typing_wait(&json!({"action": "key"})), Duration::ZERO);
    }
}
