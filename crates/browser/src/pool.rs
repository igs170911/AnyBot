//! The running browsers (one per profile), the tabs each turn owns, and when
//! they close (FR-br-2, FR-br-3, FR-br-4, NFR-br-3, NFR-br-4).

use std::collections::HashMap;
use std::collections::hash_map::Entry as Slot;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Instant;

use anybot_store::{BrowserProfile, Db, Vault, ViewCtx};
use anybot_tools::{Fills, Gate, PostCheck, Questions, ToolContext, VaultFills};
use tokio::sync::Mutex;

use crate::error::{Error, Result};
use crate::find::find_browser;
use crate::instance::Instance;
use crate::launch::{Display, StartBlocked};
use crate::page::Page;

mod popups;
mod toolbar;
mod turns;

/// Whose tab it is: tabs belong to one turn of one thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Owner {
    /// The Bot.
    pub bot_id: i64,
    /// The thread.
    pub thread_id: i64,
    /// The turn.
    pub turn_id: i64,
}

impl Owner {
    /// The owner of the tabs `ctx`'s call opens.
    pub fn of(ctx: &ToolContext) -> Self {
        Self {
            bot_id: ctx.bot_id,
            thread_id: ctx.thread_id,
            turn_id: ctx.turn_id,
        }
    }
}

/// A tab with who opened it and when it was last used.
struct Entry {
    page: Page,
    owner: Owner,
    last_used: Instant,
}

/// Looks for the machine's own browser.
pub type Finder = fn() -> Option<PathBuf>;

/// One running browser and its tabs.
struct Running {
    inst: Instance,
    tabs: Vec<Entry>,
}

pub(crate) struct Inner {
    pub(crate) db: Db,
    gate: Arc<dyn Gate>,
    exe: StdMutex<Option<PathBuf>>,
    watchdog: StdMutex<Option<PathBuf>>,
    fills: StdMutex<Option<Arc<dyn Fills>>>,
    vault: StdMutex<Option<Vault>>,
    search: StdMutex<crate::search::Endpoints>,
    running: Mutex<HashMap<i64, Running>>,
    post_check: StdMutex<Option<Arc<dyn PostCheck>>>,
    questions: StdMutex<Option<Questions>>,
    pub(crate) pin: StdMutex<Option<crate::chrome::Pin>>,
    finder: StdMutex<Option<Finder>>,
    watching: AtomicBool,
    /// A person's desktop is here: web pages are done in their own browser on it, this one is not offered.
    pub(crate) desktop_first: AtomicBool,
    pub(crate) pictures: AtomicBool,
    viewers: StdMutex<HashMap<String, usize>>,
    taken: crate::input::Taken,
    pub(crate) display: StdMutex<Option<Display>>,
    pub(crate) blocked: StdMutex<Option<StartBlocked>>,
    refused: StdMutex<HashMap<i64, String>>,
    /// The system browser (Firefox or Safari) when it is the one in use (#665).
    pub(crate) sys: Mutex<Option<crate::sys::Driver>>,
    /// A system browser to reach at an address instead of starting one (tests).
    pub(crate) sys_test: StdMutex<Option<(crate::sys::Kind, String)>>,
}

/// The browsers of this program. Cheap to clone.
#[derive(Clone)]
pub struct Browser {
    pub(crate) inner: Arc<Inner>,
}

impl std::fmt::Debug for Browser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Browser")
    }
}

/// A tab as listed for the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabView {
    /// Its number among this turn's tabs, from 1.
    pub n: usize,
    /// Whether it is the one actions use unless told otherwise.
    pub current: bool,
    /// Its address.
    pub url: String,
    /// Its title.
    pub title: String,
}

impl Browser {
    /// Browsers whose tabs are guarded by `gate`.
    pub fn new(db: Db, gate: Arc<dyn Gate>) -> Self {
        Self {
            inner: Arc::new(Inner {
                db,
                gate,
                exe: StdMutex::new(None),
                watchdog: StdMutex::new(None),
                fills: StdMutex::new(None),
                vault: StdMutex::new(None),
                search: StdMutex::new(crate::search::Endpoints::default()),
                running: Mutex::new(HashMap::new()),
                post_check: StdMutex::new(None),
                questions: StdMutex::new(None),
                pin: StdMutex::new(None),
                finder: StdMutex::new(None),
                watching: AtomicBool::new(false),
                desktop_first: AtomicBool::new(false),
                pictures: AtomicBool::new(false),
                viewers: StdMutex::new(HashMap::new()),
                taken: crate::input::Taken::default(),
                display: StdMutex::new(None),
                blocked: StdMutex::new(None),
                refused: StdMutex::new(HashMap::new()),
                sys: Mutex::new(None),
                sys_test: StdMutex::new(None),
            }),
        }
    }

    pub(crate) fn vault(&self) -> Option<Vault> {
        self.inner.vault.lock().ok().and_then(|v| v.clone())
    }

    pub(crate) fn search_endpoints(&self) -> crate::search::Endpoints {
        self.inner
            .search
            .lock()
            .map(|e| e.clone())
            .unwrap_or_default()
    }

    /// Search through these addresses instead of the real ones (tests use a local server).
    #[must_use]
    pub fn with_search_endpoints(self, exa: &str, page: &str) -> Self {
        if let Ok(mut e) = self.inner.search.lock() {
            *e = crate::search::Endpoints {
                exa: exa.to_owned(),
                page: page.to_owned(),
            };
        }
        self
    }

    pub(crate) fn taken(&self) -> &crate::input::Taken {
        &self.inner.taken
    }

    pub(crate) fn gate(&self) -> Arc<dyn Gate> {
        self.inner.gate.clone()
    }

    pub(crate) fn db(&self) -> &Db {
        &self.inner.db
    }

    /// Let `type` fill logins, cards and contacts from this vault (FR-sec-13).
    #[must_use]
    pub fn with_vault(self, vault: Vault) -> Self {
        if let Ok(mut v) = self.inner.vault.lock() {
            *v = Some(vault.clone());
        }
        self.with_fills(Arc::new(VaultFills(vault)))
    }

    /// Let `type` fill from `fills` (a hand asks the host, FR-sec-18).
    #[must_use]
    pub fn with_fills(self, fills: Arc<dyn Fills>) -> Self {
        if let Ok(mut v) = self.inner.fills.lock() {
            *v = Some(fills);
        }
        self
    }

    /// Read the words about to be sent through `check` (FR-br-19).
    #[must_use]
    pub fn with_post_check(self, check: Arc<dyn PostCheck>) -> Self {
        self.set_post_check(check);
        self
    }

    /// Like [`Browser::with_post_check`], for a browser already shared.
    pub fn set_post_check(&self, check: Arc<dyn PostCheck>) {
        if let Ok(mut c) = self.inner.post_check.lock() {
            *c = Some(check);
        }
    }

    /// Ask the person through these question cards when a check cannot run (FR-br-19).
    #[must_use]
    pub fn with_questions(self, questions: Questions) -> Self {
        self.set_questions(questions);
        self
    }

    /// Like [`Browser::with_questions`], for a browser already shared.
    pub fn set_questions(&self, questions: Questions) {
        if let Ok(mut q) = self.inner.questions.lock() {
            *q = Some(questions);
        }
    }

    pub(crate) fn post_check(&self) -> Option<Arc<dyn PostCheck>> {
        self.inner.post_check.lock().ok().and_then(|c| c.clone())
    }

    pub(crate) fn questions(&self) -> Option<Questions> {
        self.inner.questions.lock().ok().and_then(|q| q.clone())
    }

    pub(crate) fn fills(&self) -> Option<Arc<dyn Fills>> {
        self.inner.fills.lock().ok().and_then(|v| v.clone())
    }

    /// Start this program instead of looking for one (tests).
    #[must_use]
    pub fn with_executable(self, exe: PathBuf) -> Self {
        if let Ok(mut e) = self.inner.exe.lock() {
            *e = Some(exe);
        }
        self
    }

    /// Give each browser a watchdog (`program` is the AnyBot binary) that ends
    /// its process group when this program dies without a goodbye (`kill -9`).
    #[must_use]
    pub fn with_watchdog(self, program: PathBuf) -> Self {
        if let Ok(mut w) = self.inner.watchdog.lock() {
            *w = Some(program);
        }
        self
    }

    /// Quit every running browser (the program is stopping).
    pub async fn shutdown_all(&self) {
        let all: Vec<_> = self.inner.running.lock().await.drain().collect();
        for (_, run) in all {
            run.inst.shutdown().await;
        }
        self.system_close().await;
    }

    /// The browser that would be started, if there is one.
    pub fn executable(&self) -> Option<PathBuf> {
        let set = self.inner.exe.lock().ok().and_then(|e| e.clone());
        match set {
            Some(p) => p.is_file().then_some(p),
            None => {
                let finder = self.inner.finder.lock().ok().and_then(|f| *f);
                finder.unwrap_or(find_browser)()
                    .or_else(|| crate::chrome::downloaded(&self.browsers_dir()))
            }
        }
    }

    /// Whether a program was given with [`Browser::with_executable`].
    pub(crate) fn explicit(&self) -> bool {
        self.inner.exe.lock().is_ok_and(|e| e.is_some())
    }

    /// Look for the machine's own browser with `finder` (tests).
    #[must_use]
    pub fn with_finder(self, finder: Finder) -> Self {
        if let Ok(mut f) = self.inner.finder.lock() {
            *f = Some(finder);
        }
        self
    }

    pub(crate) async fn int_setting(&self, key: &str, fallback: i64) -> i64 {
        let ctx = ViewCtx {
            bot: None,
            device: None,
        };
        match self.inner.db.get_setting(key, ctx).await {
            Ok((v, _)) => v.as_i64().unwrap_or(fallback),
            Err(_) => fallback,
        }
    }

    /// The profile `ctx`'s Bot opens pages in: the one it names (by name or
    /// id) among those given to it, else its default (made the first time).
    pub async fn profile_for(
        &self,
        ctx: &ToolContext,
        named: Option<&str>,
    ) -> Result<BrowserProfile> {
        let db = &self.inner.db;
        let name = match db.get_bot(ctx.bot_id).await {
            Ok(Some(b)) => b.name,
            _ => format!("Bot {}", ctx.bot_id),
        };
        let own = db
            .default_browser_profile(ctx.bot_id, &name)
            .await
            .map_err(|e| Error::Store(e.to_string()))?;
        let Some(want) = named.filter(|n| !n.trim().is_empty()) else {
            return Ok(own);
        };
        let given = db
            .bot_browser_profiles(ctx.bot_id)
            .await
            .map_err(|e| Error::Store(e.to_string()))?;
        given
            .into_iter()
            .find(|p| p.name == want || p.id.to_string() == want)
            .ok_or_else(|| Error::NotAssigned(want.to_owned()))
    }

    fn profile_dir(&self, id: i64) -> PathBuf {
        anybot_tools::paths::data_dir(&self.inner.db)
            .join("browser/profiles")
            .join(id.to_string())
    }

    /// Open a new tab for `ctx`'s turn in `profile`, starting the browser if
    /// it is not running; the oldest unused tab of the turn is closed when
    /// the turn would go over the limit (FR-br-3).
    pub async fn new_page(&self, ctx: &ToolContext, profile: &BrowserProfile) -> Result<Page> {
        self.watch_turns();
        let max =
            usize::try_from(self.int_setting("browser.max_tabs", 6).await.max(1)).unwrap_or(6);
        let owner = Owner::of(ctx);
        let mut all = self.inner.running.lock().await;
        if all.get_mut(&profile.id).is_some_and(|r| !r.inst.alive()) {
            all.remove(&profile.id);
        }
        if let Slot::Vacant(slot) = all.entry(profile.id) {
            let exe = self.ensure_executable(ctx).await?;
            let inst = match Instance::start(&exe, &self.profile_dir(profile.id)).await {
                Ok(inst) => {
                    self.note_started(inst.display());
                    inst
                }
                Err(err) => {
                    self.note_start_error(&err);
                    return Err(err);
                }
            };
            let watchdog = self.inner.watchdog.lock().ok().and_then(|w| w.clone());
            if let (Some(program), Some(pgid)) = (watchdog, inst.pgid()) {
                anybot_tools::watchdog::start(&program, pgid);
            }
            self.watch_popups(profile.id, inst.cdp().clone(), inst.pgid());
            slot.insert(Running {
                inst,
                tabs: Vec::new(),
            });
        }
        let Some(run) = all.get_mut(&profile.id) else {
            return Err(Error::Closed);
        };
        while run.tabs.iter().filter(|e| e.owner == owner).count() >= max {
            let oldest = run
                .tabs
                .iter()
                .enumerate()
                .filter(|(_, e)| e.owner == owner)
                .min_by_key(|(_, e)| e.last_used)
                .map(|(i, _)| i);
            let Some(i) = oldest else { break };
            let gone = run.tabs.remove(i);
            run.inst.close_tab(&gone.page.tab.target_id).await;
        }
        let tab = run.inst.open_tab().await?;
        let page = Page::attach(run.inst.cdp().clone(), tab, self.inner.gate.clone()).await?;
        page.set_caller(ctx);
        page.state.set_profile(profile.id);
        run.tabs.push(Entry {
            page: page.clone(),
            owner,
            last_used: Instant::now(),
        });
        Ok(page)
    }

    /// The tab `ctx`'s turn means: number `n` of its tabs (from 1), else the
    /// one used last. Marks it as used.
    pub async fn page(&self, ctx: &ToolContext, n: Option<u64>) -> Result<Page> {
        let owner = Owner::of(ctx);
        let mut all = self.inner.running.lock().await;
        let mut mine: Vec<&mut Entry> = all
            .values_mut()
            .flat_map(|r| r.tabs.iter_mut())
            .filter(|e| e.owner == owner)
            .collect();
        let pick = match n {
            Some(n) => {
                let i = usize::try_from(n).unwrap_or(0).checked_sub(1);
                i.filter(|i| *i < mine.len()).ok_or(Error::NoSuchTab(n))?
            }
            None => mine
                .iter()
                .enumerate()
                .max_by_key(|(_, e)| e.last_used)
                .map(|(i, _)| i)
                .ok_or(Error::NoTab)?,
        };
        let entry = &mut mine[pick];
        entry.last_used = Instant::now();
        entry.page.set_caller(ctx);
        Ok(entry.page.clone())
    }

    /// The tab of the newest turn of `thread_id`, the one used last.
    pub(crate) async fn page_of_thread(&self, thread_id: i64) -> Option<Page> {
        let all = self.inner.running.lock().await;
        all.values()
            .flat_map(|r| r.tabs.iter())
            .filter(|e| e.owner.thread_id == thread_id)
            .max_by_key(|e| (e.owner.turn_id, e.last_used))
            .map(|e| e.page.clone())
    }

    /// Add `by` to the number of watchers of a tab; returns the new number.
    pub(crate) fn count_viewer(&self, target: &str, by: isize) -> usize {
        let Ok(mut v) = self.inner.viewers.lock() else {
            return 0;
        };
        let n = v.entry(target.to_owned()).or_insert(0);
        *n = n.saturating_add_signed(by);
        let now = *n;
        if now == 0 {
            v.remove(target);
        }
        now
    }

    /// The tabs of `ctx`'s turn, in the order they were opened.
    pub async fn tabs(&self, ctx: &ToolContext) -> Vec<TabView> {
        let owner = Owner::of(ctx);
        let pages: Vec<(Page, Instant)> = {
            let all = self.inner.running.lock().await;
            all.values()
                .flat_map(|r| r.tabs.iter())
                .filter(|e| e.owner == owner)
                .map(|e| (e.page.clone(), e.last_used))
                .collect()
        };
        let newest = pages.iter().map(|(_, t)| *t).max();
        let mut out = Vec::new();
        for (i, (page, used)) in pages.iter().enumerate() {
            let (url, title) = page.url_title().await;
            out.push(TabView {
                n: i + 1,
                current: Some(*used) == newest,
                url,
                title,
            });
        }
        out
    }

    /// Close one tab of `ctx`'s turn.
    pub async fn close_page(&self, ctx: &ToolContext, page: &Page) {
        let owner = Owner::of(ctx);
        let mut all = self.inner.running.lock().await;
        for run in all.values_mut() {
            if let Some(i) = run
                .tabs
                .iter()
                .position(|e| e.owner == owner && e.page.tab == page.tab)
            {
                let gone = run.tabs.remove(i);
                run.inst.close_tab(&gone.page.tab.target_id).await;
            }
        }
    }

    /// How many browsers are running (tests, the manage page).
    pub async fn running(&self) -> usize {
        self.inner.running.lock().await.len()
    }
}
