//! Desktops of their own: while another conversation uses the person's screen, a Bot can be given a desktop of
//! its own on the same computer (Linux: an Xvfb display, `xvfb_desk`), so it works instead of waiting. Each Bot
//! keeps its desktop across turns; one unused for [`IDLE`] is closed. Which call goes there is decided above
//! (the host's hold on the screen); this keeps the desktops and runs a call on one.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use anybot_tools::{BoxFuture, Note, PermitCheck, Tool, ToolContext, ToolOutput};
use serde_json::Value;
use tokio::sync::Mutex;

use crate::backend::{Backend, NotReady};
use crate::screen::Screen;
use crate::words;

/// How long a desktop nobody used stays open.
pub const IDLE: Duration = Duration::from_secs(600);
/// How often desktops are looked at to close the idle ones.
const SWEEP: Duration = Duration::from_secs(60);

/// One desktop of its own, as its opener made it.
pub struct Desk {
    /// What sees and drives it.
    pub backend: Arc<dyn Backend>,
    /// Its name for the Bot (`:91`).
    pub name: String,
    /// What runs it: dropping this closes the desktop.
    pub keep: Box<dyn Send + Sync>,
}

/// Opens a desktop of its own, or says why it cannot.
pub type DeskOpener = Arc<dyn Fn() -> BoxFuture<'static, Result<Desk, NotReady>> + Send + Sync>;

struct Open {
    screen: Screen,
    name: String,
    used: Instant,
    /// The conversation that used it last (its live view shows this desktop).
    thread: i64,
    /// The live video's key: a number no machine has.
    key: i64,
    _keep: Box<dyn Send + Sync>,
}

type Map = Mutex<HashMap<i64, Open>>;

/// The desktops of their own of one computer, by Bot; cheap to clone.
#[derive(Clone)]
pub struct Desks {
    opener: DeskOpener,
    open: Arc<Map>,
    idle: Duration,
    keys: Arc<AtomicI64>,
}

impl Desks {
    /// Desktops opened by `opener`, closed after [`IDLE`].
    pub fn new(opener: DeskOpener) -> Self {
        Self {
            opener,
            open: Arc::default(),
            idle: IDLE,
            keys: Arc::new(AtomicI64::new(0)),
        }
    }

    /// Close desktops unused for this long instead (tests).
    #[must_use]
    pub fn with_idle(mut self, idle: Duration) -> Self {
        self.idle = idle;
        self
    }

    /// The Bot's desktop as a screen, when it has one: it counts as used, by `thread`.
    pub(crate) async fn screen_of(&self, bot: i64, thread: i64) -> Option<(Screen, String)> {
        let mut open = self.open.lock().await;
        let o = open.get_mut(&bot)?;
        o.used = Instant::now();
        o.thread = thread;
        Some((o.screen.clone(), o.name.clone()))
    }

    /// Open a desktop for the Bot (`parent` lends it its gate and fills) and give its screen and name.
    pub(crate) async fn open_for(
        &self,
        parent: &Screen,
        bot: i64,
        thread: i64,
    ) -> Result<(Screen, String), NotReady> {
        let mut open = self.open.lock().await;
        if let Some(o) = open.get_mut(&bot) {
            o.used = Instant::now();
            o.thread = thread;
            return Ok((o.screen.clone(), o.name.clone()));
        }
        let desk = (self.opener)().await?;
        let screen = parent.on_desk(desk.backend);
        let key = -1 - self.keys.fetch_add(1, Ordering::Relaxed);
        let first = open.is_empty();
        open.insert(
            bot,
            Open {
                screen: screen.clone(),
                name: desk.name.clone(),
                used: Instant::now(),
                thread,
                key,
                _keep: desk.keep,
            },
        );
        if first {
            sweep_later(Arc::downgrade(&self.open), self.idle);
        }
        Ok((screen, desk.name))
    }

    /// The desktop conversation `thread` used last, for its live view: the video key and what to grab.
    pub async fn for_thread(&self, thread: i64) -> Option<(i64, Arc<dyn Backend>)> {
        let open = self.open.lock().await;
        open.values()
            .filter(|o| o.thread == thread)
            .max_by_key(|o| o.used)
            .map(|o| (o.key, o.screen.backend().clone()))
    }

    /// Close the desktops nobody used for the idle time; how many are left.
    pub async fn close_idle(&self) -> usize {
        close_idle(&self.open, self.idle).await
    }

    /// Close every desktop (AnyBot is stopping).
    pub async fn close_all(&self) {
        self.open.lock().await.clear();
    }
}

async fn close_idle(open: &Map, idle: Duration) -> usize {
    let mut open = open.lock().await;
    open.retain(|_, o| o.used.elapsed() < idle);
    open.len()
}

/// Close idle desktops every so often while any is open (and the desktops are still there).
fn sweep_later(open: Weak<Map>, idle: Duration) {
    let every = SWEEP.min(idle.max(Duration::from_millis(20)));
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(every).await;
            let Some(open) = open.upgrade() else { return };
            if close_idle(&open, idle).await == 0 {
                return;
            }
        }
    });
}

impl Screen {
    /// Give Bots desktops of their own, opened by `opener`, when the caller asks for one.
    #[must_use]
    pub fn with_desks(mut self, desks: Desks) -> Self {
        self.desks = Some(desks);
        self
    }

    /// The desktops of their own, when this computer can make them.
    pub fn desks(&self) -> Option<&Desks> {
        self.desks.as_ref()
    }

    /// Run `args` on the Bot's own desktop: the one it has, or — when `holder` (the Bot using the person's screen)
    /// is given — a new one, with words that tell the Bot where it is. `None` when the call is not for a desktop
    /// of its own (the caller runs it on the person's screen); `Err` when a new one could not be opened.
    pub async fn run_on_desk(
        &self,
        args: Value,
        ctx: ToolContext,
        check: &Arc<dyn PermitCheck>,
        holder: Option<&str>,
    ) -> Result<Option<ToolOutput>, NotReady> {
        let Some(desks) = self.desks.as_ref() else {
            return Ok(None);
        };
        if let Some((screen, _)) = desks.screen_of(ctx.bot_id, ctx.thread_id).await {
            return Ok(Some(computer_of(&screen, check).run(args, ctx).await));
        }
        let Some(holder) = holder else {
            return Ok(None);
        };
        let (screen, name) = desks.open_for(self, ctx.bot_id, ctx.thread_id).await?;
        let mut out = computer_of(&screen, check).run(args, ctx).await;
        out.text = format!("{}\n{}", words::own_desk(holder, &name), out.text);
        Ok(Some(out))
    }

    /// The `computer` tool of a hand: a call the host sends with `desk` (the name of the Bot using this computer's
    /// screen) runs on the Bot's own desktop, as does every call of a Bot that has one.
    pub fn desk_tools(&self, check: &Arc<dyn PermitCheck>) -> Vec<Arc<dyn Tool>> {
        let inner = computer_of(self, check);
        if self.desks.is_none() {
            return vec![inner];
        }
        vec![Arc::new(DeskRouted {
            inner,
            screen: self.clone(),
            check: check.clone(),
        })]
    }
}

fn computer_of(screen: &Screen, check: &Arc<dyn PermitCheck>) -> Arc<dyn Tool> {
    let mut tools = screen.tools(check);
    tools.remove(0)
}

/// A hand's `computer` tool that goes to the Bot's own desktop when the host says so.
struct DeskRouted {
    inner: Arc<dyn Tool>,
    screen: Screen,
    check: Arc<dyn PermitCheck>,
}

impl Tool for DeskRouted {
    fn name(&self) -> &str {
        self.inner.name()
    }
    fn description(&self) -> &str {
        self.inner.description()
    }
    fn notes(&self) -> &[Note] {
        self.inner.notes()
    }
    fn schema(&self) -> Value {
        self.inner.schema()
    }
    fn category(&self) -> Option<&str> {
        self.inner.category()
    }
    fn kind(&self) -> Option<&'static str> {
        self.inner.kind()
    }
    fn ready(&self) -> bool {
        self.inner.ready()
    }
    fn one_at_a_time(&self) -> bool {
        self.inner.one_at_a_time()
    }
    fn items_field(&self, args: &Value) -> Option<&'static str> {
        self.inner.items_field(args)
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            let holder = args.get("desk").and_then(Value::as_str).map(str::to_owned);
            let routed = self
                .screen
                .run_on_desk(args.clone(), ctx.clone(), &self.check, holder.as_deref())
                .await;
            match routed {
                Ok(Some(out)) => out,
                Ok(None) => self.inner.run(args, ctx).await,
                Err(why) => ToolOutput::error(words::not_ready(&why)),
            }
        })
    }
}

#[cfg(test)]
mod tests;
