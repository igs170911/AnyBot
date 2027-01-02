//! The backend that gets its driver ready first (FR-scr-21, FR-scr-24): the
//! first time it is used it finds or downloads the driver and opens it; when
//! that cannot be done it says why, and keeps saying it until it is asked to
//! try again.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anybot_tools::BoxFuture;
use tokio::sync::Mutex;

use crate::backend::{
    Act, App, Backend, Beyond, Element, Error, NotReady, Rect, Result, Shot, Status, WindowInfo,
};
use crate::frame::Frame;
use crate::provision::Provision;
use crate::shoot::Raw;

/// How long a failed preparation is cached before the next call tries again on its own.
const RETRY_COOLDOWN: Duration = Duration::from_secs(5);

/// How old the last answer about a ready driver may be before a peek renews it (in the background).
const PEEK_AGE: Duration = Duration::from_secs(5);

/// The last answer of a ready driver and whether someone is already renewing it.
#[derive(Default)]
struct Seen {
    last: std::sync::Mutex<Option<(Status, Instant)>>,
    renewing: std::sync::atomic::AtomicBool,
}

enum Slot {
    Ready(Arc<dyn Backend>),
    Failed(NotReady, Instant),
}

/// Opens the backend that talks to the driver at a path.
pub type Opener =
    Arc<dyn Fn(PathBuf) -> std::result::Result<Arc<dyn Backend>, NotReady> + Send + Sync>;

/// A backend that is not there until its driver is.
pub struct Prepared {
    provision: Provision,
    opener: Option<Opener>,
    /// Whether this machine shows a desktop now (one may start after this program did).
    desktop: Box<dyn Fn() -> bool + Send + Sync>,
    retry_cooldown: Duration,
    state: Mutex<Option<Slot>>,
    /// The backend that is ready, for what is asked without waiting ([`Prepared::open`]).
    open: std::sync::Mutex<Option<Arc<dyn Backend>>>,
    peek_age: Duration,
    seen: Arc<Seen>,
}

impl Prepared {
    /// `desktop` says whether this machine shows one now; `opener` is how the driver is spoken to, `None` while no adapter exists.
    pub fn new(
        provision: Provision,
        opener: Option<Opener>,
        desktop: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Self {
        Self {
            provision,
            opener,
            desktop: Box::new(desktop),
            retry_cooldown: RETRY_COOLDOWN,
            state: Mutex::new(None),
            open: std::sync::Mutex::new(None),
            peek_age: PEEK_AGE,
            seen: Arc::new(Seen::default()),
        }
    }

    /// Override how old a remembered answer may be before a peek renews it.
    #[must_use]
    pub fn with_peek_age(mut self, age: Duration) -> Self {
        self.peek_age = age;
        self
    }

    fn remember(&self, status: &Status) {
        remember(&self.seen, status);
    }

    /// Override how long a failed preparation is cached before retrying automatically.
    #[must_use]
    pub fn with_retry_cooldown(mut self, cooldown: Duration) -> Self {
        self.retry_cooldown = cooldown;
        self
    }

    /// The backend that is ready now, told without waiting for one that is being got ready.
    fn open(&self) -> Option<Arc<dyn Backend>> {
        self.open.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn set_open(&self, b: Option<Arc<dyn Backend>>) {
        *self.open.lock().unwrap_or_else(|e| e.into_inner()) = b;
    }

    async fn make(&self) -> std::result::Result<Arc<dyn Backend>, NotReady> {
        if !(self.desktop)() {
            return Err(NotReady::new("no_desktop"));
        }
        let path = self.provision.ensure().await?;
        let open = self
            .opener
            .as_ref()
            .ok_or_else(|| NotReady::new("no_adapter"))?;
        open(path)
    }

    /// A ready driver's status as last seen: the driver is not asked on every peek (it takes about a tenth of a
    /// second), an old answer is renewed in the background, and the first one is asked for.
    async fn peek_ready(&self, b: Arc<dyn Backend>) -> Status {
        let known = self
            .seen
            .last
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let Some((status, at)) = known else {
            let status = b.status().await;
            self.remember(&status);
            return status;
        };
        if at.elapsed() >= self.peek_age
            && !self
                .seen
                .renewing
                .swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            let seen = self.seen.clone();
            tokio::spawn(async move {
                let fresh = b.status().await;
                remember(&seen, &fresh);
                seen.renewing
                    .store(false, std::sync::atomic::Ordering::SeqCst);
            });
        }
        status
    }

    /// Pass on what `b` answered. When its desktop is gone it is let go of, so the next one to ask opens the desktop
    /// that is there now (INV-live-4).
    async fn kept<T>(&self, b: &Arc<dyn Backend>, got: Result<T>) -> Result<T> {
        if let Err(Error::Gone(why)) = &got {
            let mut state = self.state.lock().await;
            if matches!(state.as_ref(), Some(Slot::Ready(now)) if Arc::ptr_eq(now, b)) {
                eprintln!("the screen's desktop is gone, opening it again: {why}");
                *state = None;
                self.set_open(None);
                *self.seen.last.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
        }
        got
    }

    async fn ready(&self) -> Result<Arc<dyn Backend>> {
        self.get().await.map_err(Error::NotReady)
    }

    async fn get(&self) -> std::result::Result<Arc<dyn Backend>, NotReady> {
        let mut state = self.state.lock().await;
        let retry = match state.as_ref() {
            None => true,
            Some(Slot::Ready(_)) => false,
            Some(Slot::Failed(_, at)) => at.elapsed() >= self.retry_cooldown,
        };
        if retry {
            *state = Some(match self.make().await {
                Ok(b) => {
                    self.set_open(Some(b.clone()));
                    Slot::Ready(b)
                }
                Err(n) => Slot::Failed(n, Instant::now()),
            });
        }
        match state.as_ref() {
            Some(Slot::Ready(b)) => Ok(b.clone()),
            Some(Slot::Failed(n, _)) => Err(n.clone()),
            None => Err(NotReady::new("no_driver")),
        }
    }
}

/// Whether getting past this reason shows the person a window of the desktop to answer: they said no, or have not
/// answered, and are not asked over and over.
fn asks_the_person(code: &str) -> bool {
    code.starts_with("portal_") || code == "mac_permission"
}

fn remember(seen: &Seen, status: &Status) {
    let mut last = seen.last.lock().unwrap_or_else(|e| e.into_inner());
    *last = Some((status.clone(), Instant::now()));
}

impl Backend for Prepared {
    fn status(&self) -> BoxFuture<'_, Status> {
        Box::pin(async move {
            match self.get().await {
                Ok(b) => {
                    let status = b.status().await;
                    self.remember(&status);
                    status
                }
                Err(n) => Status::NotReady(n),
            }
        })
    }

    fn shot(&self) -> BoxFuture<'_, Result<Shot>> {
        Box::pin(async move {
            let b = self.ready().await?;
            self.kept(&b, b.shot().await).await
        })
    }

    fn shot_of(&self, frame: Frame) -> BoxFuture<'_, Result<Shot>> {
        Box::pin(async move {
            let b = self.ready().await?;
            self.kept(&b, b.shot_of(frame).await).await
        })
    }

    fn front(&self) -> BoxFuture<'_, Result<App>> {
        Box::pin(async move {
            let b = self.ready().await?;
            self.kept(&b, b.front().await).await
        })
    }

    fn front_rect(&self, front: &App) -> BoxFuture<'_, Option<Rect>> {
        let front = front.clone();
        Box::pin(async move { self.get().await.ok()?.front_rect(&front).await })
    }

    fn windows(&self) -> BoxFuture<'_, Vec<WindowInfo>> {
        Box::pin(async move {
            match self.get().await {
                Ok(b) => b.windows().await,
                Err(_) => Vec::new(),
            }
        })
    }

    fn raise(&self, window: &WindowInfo) -> BoxFuture<'_, Result<bool>> {
        let window = window.clone();
        Box::pin(async move {
            let b = self.ready().await?;
            self.kept(&b, b.raise(&window).await).await
        })
    }

    fn close(&self, window: &WindowInfo) -> BoxFuture<'_, Result<bool>> {
        let window = window.clone();
        Box::pin(async move {
            let b = self.ready().await?;
            self.kept(&b, b.close(&window).await).await
        })
    }

    fn beyond(&self, name: &str) -> BoxFuture<'_, Vec<Beyond>> {
        let name = name.to_owned();
        Box::pin(async move {
            match self.get().await {
                Ok(b) => b.beyond(&name).await,
                Err(_) => Vec::new(),
            }
        })
    }

    fn act(&self, act: Act) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            let b = self.ready().await?;
            self.kept(&b, b.act(act).await).await
        })
    }

    fn copied(&self) -> BoxFuture<'_, Option<String>> {
        Box::pin(async move { self.get().await.ok()?.copied().await })
    }

    fn unreadable(&self) -> BoxFuture<'_, bool> {
        let open = self.open();
        Box::pin(async move {
            match open {
                Some(b) => b.unreadable().await,
                None => false,
            }
        })
    }

    fn cursor(&self) -> Option<(i32, i32)> {
        self.open()?.cursor()
    }

    fn user_activity(&self) -> Option<Arc<crate::user::Activity>> {
        self.open()?.user_activity()
    }

    fn wake(&self) {
        if let Some(b) = self.open() {
            b.wake();
        }
    }

    fn act_by_person(&self, act: Act) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            let b = self.ready().await?;
            self.kept(&b, b.act_by_person(act).await).await
        })
    }

    fn holds(&self, key: &str) -> bool {
        self.open().is_some_and(|b| b.holds(key))
    }

    fn find(&self, name: &str) -> BoxFuture<'_, Vec<Element>> {
        let name = name.to_owned();
        Box::pin(async move {
            match self.get().await {
                Ok(b) => b.find(&name).await,
                Err(_) => Vec::new(),
            }
        })
    }

    fn live(&self) -> BoxFuture<'_, Result<Frame>> {
        Box::pin(async move {
            let b = self.ready().await?;
            self.kept(&b, b.live().await).await
        })
    }

    fn look(&self, wait: Duration) -> BoxFuture<'_, Result<Option<Raw>>> {
        Box::pin(async move {
            let b = self.ready().await?;
            self.kept(&b, b.look(wait).await).await
        })
    }

    fn live_size(&self) -> BoxFuture<'_, Option<(u32, u32)>> {
        Box::pin(async move { self.get().await.ok()?.live_size().await })
    }

    fn peek(&self) -> BoxFuture<'_, Status> {
        Box::pin(async move {
            let ready = {
                let state = self.state.lock().await;
                match state.as_ref() {
                    Some(Slot::Ready(b)) => Ok(b.clone()),
                    Some(Slot::Failed(n, _)) => Err(Status::NotReady(n.clone())),
                    None if !(self.desktop)() => Err(Status::NotReady(NotReady::new("no_desktop"))),
                    None => Err(Status::NotReady(NotReady::new("not_checked"))),
                }
            };
            match ready {
                Ok(b) => self.peek_ready(b).await,
                Err(s) => s,
            }
        })
    }

    fn revive(&self) -> BoxFuture<'_, Status> {
        Box::pin(async move {
            let known = self.peek().await;
            match &known {
                Status::NotReady(n) if !asks_the_person(&n.code) => self.status().await,
                _ => known,
            }
        })
    }

    fn ask_anew(&self) {
        let open = self.open.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let _ = open.map(|b| b.ask_anew());
    }

    fn recheck(&self) -> BoxFuture<'_, Status> {
        Box::pin(async move {
            self.ask_anew();
            *self.state.lock().await = None;
            self.set_open(None);
            *self.seen.last.lock().unwrap_or_else(|e| e.into_inner()) = None;
            self.status().await
        })
    }
}
