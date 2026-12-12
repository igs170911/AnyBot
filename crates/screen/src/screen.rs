//! What the tool shares between calls: the backend, the permission gate, each
//! Bot's table of numbers and who is using the screen, and the few things every
//! action does (look, wait for the picture to settle, ask the gate).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anybot_store::ViewCtx;
use anybot_tools::{Fills, Gate, GateCall, ToolContext, Verdict};
use serde_json::json;

use crate::backend::{App, Backend, Error, Shot, Status};
use crate::frame::{Frame, fit};
use crate::redact;
use crate::table::{Delta, Table, View};
use crate::words;

/// How long to wait for a picture to stop changing (FR-scr-5).
pub const SETTLE_MAX: Duration = Duration::from_millis(2200);

/// How long "the backend works" is believed without asking again (#533: asking costs a driver call per action).
const READY_FOR: Duration = Duration::from_secs(5);
/// How long the screen may look the same before its numbered elements are read again.
pub(crate) const SEEN_FOR: Duration = Duration::from_secs(30);

/// The last full look: while the quick picture is still (nearly) the one it was made of, so is everything it found (#533).
struct Looked {
    shot: Shot,
    at: Instant,
}

#[derive(Default)]
struct Shared {
    tables: Mutex<HashMap<i64, Table>>,
    asks: AtomicU64,
    ready_until: Mutex<Option<Instant>>,
    looked: Mutex<Option<Looked>>,
    /// The latest quick picture, whoever took it: what the screen looked like just before an action.
    seen_last: Mutex<Option<Frame>>,
    /// The last look was given again without reading: the next one on the same picture reads.
    kept_twice: std::sync::atomic::AtomicBool,
    /// Text typed into a field, to be found in it by the look after the action (#564).
    typed: Mutex<Option<crate::typed::Typed>>,
    /// Sends in flight and the words typed for them, per Bot (#685).
    posting: crate::posting::Posting,
    /// Last click/drag target in screen pixels per Bot, drawn as a crosshair on the next picture.
    last_click: Mutex<HashMap<i64, (i32, i32)>>,
    /// Effective screen-to-shown scale of the last picture sent to each Bot.
    shown_scale: Mutex<HashMap<i64, f64>>,
}

/// The screen tool's state; cheap to clone.
#[derive(Clone)]
pub struct Screen {
    pub(crate) backend: Arc<dyn Backend>,
    gate: Arc<dyn Gate>,
    shared: Arc<Shared>,
    settle: Duration,
    fills: Option<Arc<dyn Fills>>,
    pub(crate) desks: Option<crate::desks::Desks>,
}

/// One look at the screen, after covering what must be covered and numbering it.
pub(crate) struct Seen {
    pub shot: Shot,
    pub delta: Delta,
    pub view: View,
    /// Screen pixels to one pixel of the picture the model gets.
    pub scale: f64,
    /// A code only a person may read is on the screen (its picture covered): the number of its field, if any (#585).
    pub captcha: Option<Option<u32>>,
}

/// What the gate is told about an action on the screen (FR-scr-10).
pub(crate) struct Facts {
    /// The program, not the window title.
    pub app: String,
    pub title: String,
    /// The text on the button or field.
    pub text: String,
}

/// Where the elements of a look are (the window they belong to): only a change there makes them untrue; `None` when the
/// look has none, and the whole picture counts.
fn region(shot: &Shot) -> Option<crate::backend::Rect> {
    let mut it = shot.elements.iter().map(|e| e.rect);
    let first = it.next()?;
    let (x0, y0, x1, y1) = it.fold(
        (first.x, first.y, first.x + first.w, first.y + first.h),
        |(a, b, c, d), r| (a.min(r.x), b.min(r.y), c.max(r.x + r.w), d.max(r.y + r.h)),
    );
    Some(crate::backend::Rect {
        x: x0,
        y: y0,
        w: x1 - x0,
        h: y1 - y0,
    })
}

/// Whether the picture `now` still shows what `shot` read: (nearly) the same inside the window of its elements.
fn still(shot: &Shot, now: &Frame) -> bool {
    shot.frame.nearly_in(now, region(shot))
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
            settle: Duration::from_millis(80),
            fills: None,
            desks: None,
        }
    }

    /// The same tool on a desktop of its own (`backend`): the same gate, fills and pace, a look and numbers of its own.
    pub(crate) fn on_desk(&self, backend: Arc<dyn Backend>) -> Self {
        Self {
            backend,
            gate: self.gate.clone(),
            shared: Arc::default(),
            settle: self.settle,
            fills: self.fills.clone(),
            desks: None,
        }
    }

    /// Let `type` fill a saved login, card or contact from `fills` (a hand asks the host, FR-sec-18).
    #[must_use]
    pub fn with_fills(mut self, fills: Arc<dyn Fills>) -> Self {
        self.fills = Some(fills);
        self
    }

    pub(crate) fn posting(&self) -> &crate::posting::Posting {
        &self.shared.posting
    }

    /// How long a send is given to show on the screen: with the pace of the screen, at most 8 seconds (tests use none).
    pub(crate) fn confirm_wait(&self) -> Duration {
        (self.settle * 400).min(Duration::from_secs(8))
    }

    pub(crate) fn fills(&self) -> Option<Arc<dyn Fills>> {
        self.fills.clone()
    }

    /// Wait this long after an action before the first look (tests use none).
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
    pub(crate) async fn glance(&self) -> Result<Frame, String> {
        let f = self.backend.live().await.map_err(|e| said(&e))?;
        *lock(&self.shared.seen_last) = Some(f.clone());
        Ok(f)
    }

    /// Text was typed into the field `field`: the look after the action checks that it is there (#564).
    pub(crate) fn expect_typed(&self, field: String, text: String) {
        *lock(&self.shared.typed) = Some(crate::typed::Typed { field, text });
    }

    /// The last full look while it may still be used for what an action points at: not old, with elements, and with
    /// the same program and window in front as now.
    pub(crate) async fn kept(&self) -> Option<Shot> {
        let shot = {
            let looked = lock(&self.shared.looked);
            let l = looked.as_ref()?;
            (!l.shot.elements.is_empty() && l.at.elapsed() < SEEN_FOR).then(|| l.shot.clone())?
        };
        let front = self.backend.front().await.ok()?;
        (front == shot.front).then_some(shot)
    }

    /// What an action did (OLD AnyBot's step result, #585): once the screen settles its elements are read, so the model
    /// is told in the same call what came, went and changed, with their numbers, and the whole list when the window or
    /// the page changed; the picture of this look goes to a model that sees (`observe`, #697). `args` are the action's,
    /// for how long typed text is given to catch up.
    pub(crate) async fn after(
        &self,
        ctx: &ToolContext,
        what: String,
        args: &serde_json::Value,
    ) -> Result<(crate::Outcome, Seen), String> {
        let before = lock(&self.shared.seen_last).clone();
        let front_before = self.last_front(ctx.bot_id);
        tokio::time::sleep(self.typing_wait(args)).await;
        let shot = self.settled().await?;
        let typed = lock(&self.shared.typed).take();
        let missed = typed.and_then(|t| crate::typed::missing(&t, &shot));
        let seen = self.see(ctx, shot).await;
        // a send is read back and told in the same result (#685)
        let (seen, sent) = crate::posting::after(self, ctx, seen).await;
        let what = sent.map_or(what.clone(), |line| format!("{what}\n{line}"));
        let o = crate::outcome::of(what, front_before, before.as_ref(), missed, &seen);
        Ok((o, seen))
    }

    /// Read the screen with its elements (with `frame`, a quick picture just taken, as its picture when the backend can),
    /// and keep the look for the next time.
    async fn read(&self, frame: Option<Frame>) -> Result<Shot, String> {
        let shot = match frame {
            Some(f) => self.backend.shot_of(f).await,
            None => self.backend.shot().await,
        };
        let shot = shot.map_err(|e| said(&e))?;
        self.shared.kept_twice.store(false, Ordering::Release);
        *lock(&self.shared.looked) = Some(Looked {
            shot: shot.clone(),
            at: Instant::now(),
        });
        Ok(shot)
    }

    /// The screen as it is now, with its elements. When the pixels are (but for a blinking cursor) the ones of the last
    /// full look, that look is still true and is not made again (#533); when they are not, the elements are read again,
    /// so a number from an old look never points at what is there now (#538).
    pub(crate) async fn shot(&self) -> Result<Shot, String> {
        let glance = self.glance().await.ok();
        let same = glance.as_ref().and_then(|g| {
            let looked = lock(&self.shared.looked);
            let l = looked.as_ref()?;
            let kept = !l.shot.elements.is_empty() && still(&l.shot, g);
            (kept && l.at.elapsed() < SEEN_FOR).then(|| l.shot.clone())
        });
        if let Some(shot) = same {
            // the program in front can change without a pixel of its window changing: then the look is made again
            // a look asked again on the same picture is read again: the Bot did not find what it looks for, and a program
            // can fill in its elements after its picture is drawn (#538: a page that just opened)
            if self.backend.front().await.is_ok_and(|f| f == shot.front)
                && !self.shared.kept_twice.swap(true, Ordering::AcqRel)
            {
                return Ok(shot);
            }
        }
        self.read(glance).await
    }

    /// The look after an action, once the picture has stopped changing, for at most a second (FR-scr-5). The quick
    /// pictures, which cost almost nothing, are compared until two in a row are (nearly) the same in the window looked at
    /// last; then the elements are read once, and a quick picture afterwards that is (nearly) the one the read began with
    /// in the window of the elements says nothing moved meanwhile and they are true; else, or when the read found no
    /// elements yet (a dialog comes up before it can be read), they are read again (#538: no long pause first, and
    /// nothing a read missed is believed).
    pub(crate) async fn settled(&self) -> Result<Shot, String> {
        let end = Instant::now() + SETTLE_MAX;
        let mut within = lock(&self.shared.looked)
            .as_ref()
            .and_then(|l| region(&l.shot));
        // what an action does shows a moment later: give the UI a brief beat before the first glance
        let before_act = lock(&self.shared.seen_last).clone();
        tokio::time::sleep(self.settle.saturating_mul(2)).await;
        let mut prev = self.glance().await.ok();
        // if nothing changed yet right after the action, give slow toolkits one more beat before concluding unchanged
        if !self.settle.is_zero()
            && matches!((&before_act, &prev), (Some(a), Some(b)) if a.nearly_in(b, within))
        {
            tokio::time::sleep(self.settle).await;
            prev = self.glance().await.ok();
        }
        // a window with no elements at all (a terminal) stays so: only one more reading is given to it
        let mut empty_again = true;
        loop {
            while Instant::now() < end {
                tokio::time::sleep(self.settle).await;
                let cur = self.glance().await.ok();
                let same = matches!((&prev, &cur), (Some(a), Some(b)) if a.nearly_in(b, within));
                prev = cur;
                if same || prev.is_none() {
                    break;
                }
            }
            let shot = self.read(prev.take()).await?;
            prev = self.glance().await.ok();
            let waits = shot.elements.is_empty() && std::mem::take(&mut empty_again);
            let done = !waits && prev.as_ref().is_none_or(|f| still(&shot, f));
            if done || Instant::now() >= end {
                return Ok(shot);
            }
            within = region(&shot);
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
        // a code only a person may read is covered whatever the setting: the model never solves it (#585)
        let code = crate::captcha::cover(&mut shot);
        let (_, _, scale) = fit(shot.frame.w, shot.frame.h);
        let mut tables = lock(&self.shared.tables);
        let table = tables.entry(ctx.bot_id).or_default();
        let delta = table.update(&shot);
        let view = table.view().clone();
        let captcha = code.map(|c| {
            c.field
                .and_then(|k| view.0.iter().find(|e| e.el.key == k).map(|e| e.n))
        });
        Seen {
            shot,
            delta,
            view,
            scale,
            captcha,
        }
    }

    /// Look now.
    pub(crate) async fn look(&self, ctx: &ToolContext) -> Result<Seen, String> {
        let shot = self.shot().await?;
        Ok(self.see(ctx, shot).await)
    }

    /// Look now and read the elements again even when the picture is the one of the last look: a program can fill in its
    /// elements after its picture is drawn (#538: a page that just opened).
    pub(crate) async fn look_again(&self, ctx: &ToolContext) -> Result<Seen, String> {
        let shot = self.read(None).await?;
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

    /// Remember where an action clicked/dragged so the next screenshot marks the hit point.
    pub(crate) fn note_click(&self, bot: i64, at: (i32, i32)) {
        lock(&self.shared.last_click).insert(bot, at);
    }

    /// Take the last click/drag point for `bot`, if any.
    pub(crate) fn take_click(&self, bot: i64) -> Option<(i32, i32)> {
        lock(&self.shared.last_click).remove(&bot)
    }

    /// Record the actual screen-to-picture scale of the image sent to `bot`.
    pub(crate) fn set_shown_scale(&self, bot: i64, scale: f64) {
        if scale > 0.0 {
            lock(&self.shared.shown_scale).insert(bot, scale);
        }
    }

    /// Actual screen-to-picture scale of the last image sent to `bot`.
    pub(crate) fn shown_scale(&self, bot: i64) -> Option<f64> {
        lock(&self.shared.shown_scale).get(&bot).copied()
    }

    /// The numbered elements this Bot was last given.
    pub(crate) fn numbers(&self, bot: i64) -> View {
        lock(&self.shared.tables)
            .get(&bot)
            .map(|t| t.view().clone())
            .unwrap_or_default()
    }

    /// The program that was in front when this Bot last looked.
    pub(crate) fn last_front(&self, bot: i64) -> Option<App> {
        lock(&self.shared.tables)
            .get(&bot)
            .and_then(|t| t.front().cloned())
    }

    async fn check_gate(
        &self,
        ctx: &ToolContext,
        tool: &str,
        category: Option<&str>,
        args: serde_json::Value,
    ) -> Result<(), String> {
        let n = self.shared.asks.fetch_add(1, Ordering::Relaxed);
        let call = GateCall {
            bot_id: ctx.bot_id,
            thread_id: ctx.thread_id,
            turn_id: ctx.turn_id,
            step: ctx.step,
            call_id: format!("{}~scr{n}", ctx.call_id),
            tool: tool.to_owned(),
            category: category.map(str::to_owned),
            args,
            stop: ctx.stop.clone(),
        };
        match self.gate.check(&call).await {
            Verdict::Allow(_) => Ok(()),
            Verdict::Deny(why) => Err(why),
        }
    }

    /// Ask the gate whether the Bot may read the file `path`, the way the read tool is asked.
    pub(crate) async fn ask_read(&self, ctx: &ToolContext, path: &str) -> Result<(), String> {
        self.check_gate(ctx, "read_file", None, json!({ "path": path }))
            .await
            .map_err(|why| words::blocked(&why))
    }

    /// Ask the permission gate about one action on the screen, `kind` being `look` or `operate`.
    pub(crate) async fn ask(&self, ctx: &ToolContext, kind: &str, f: &Facts) -> Result<(), String> {
        let args = json!({
            "action": kind, "judged": true,
            "app": f.app, "title": f.title, "text": f.text,
        });
        self.check_gate(ctx, "computer", Some("screen"), args)
            .await
            .map_err(|why| words::blocked(&why))
    }

    /// Ask the gate whether secret `id` of `kind` may be typed where the screen shows `address` (empty when it
    /// cannot be read); `listed` is whether a login lists that site (FR-sec-13 to FR-sec-15).
    pub(crate) async fn ask_fill(
        &self,
        ctx: &ToolContext,
        id: i64,
        kind: &str,
        listed: bool,
        address: &str,
    ) -> Result<(), String> {
        let args = json!({ "action": "fill", "url": address, "secret": id, "kind": kind, "listed": listed });
        self.check_gate(ctx, "computer", Some("secret"), args)
            .await
            .map_err(|why| words::fill_refused(&why))
    }
}

impl std::fmt::Debug for Screen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Screen")
    }
}

#[cfg(test)]
mod tests;
