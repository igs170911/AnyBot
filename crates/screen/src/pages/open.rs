//! Opening a page in a window of the Bot's own, and knowing which window that is.

use std::time::{Duration, Instant};

use anybot_tools::ToolContext;

use crate::act::raise;
use crate::backend::{Act, WindowInfo};
use crate::native_act::is_browser;
use crate::screen::Screen;

/// The longest a new browser window is waited for once a browser is in front.
const SHOWS: Duration = Duration::from_secs(4);
const LOOK_EVERY: Duration = Duration::from_millis(100);
/// How long a new window has to come to the front by itself.
const COMES_BY_ITSELF: Duration = Duration::from_millis(700);
/// As many windows as a desktop's list holds: a longer one is cut, and a window missing in it is not a new one.
const FULL_LIST: usize = 24;
/// Closes the tab in front, in every browser.
const CLOSE_TAB: &str = if cfg!(target_os = "macos") {
    "cmd+w"
} else {
    "ctrl+w"
};

/// Where the next page goes.
pub(crate) struct Plan {
    /// The windows that were open before it.
    before: Vec<WindowInfo>,
    /// The Bot's own window it is another tab of.
    tab_of: Option<i64>,
}

impl Plan {
    /// Whether the page gets a window of its own.
    pub(crate) fn new_window(&self) -> bool {
        self.tab_of.is_none()
    }
}

/// Get ready to open a page for this turn: its own window comes to the front when the page can go there; else room is
/// made for another. A page to `keep` always has a window to itself.
pub(crate) async fn plan(s: &Screen, ctx: &ToolContext, keep: bool) -> Plan {
    let before = s.backend.windows().await;
    let mine = s.pages().room(ctx, &before).filter(|_| !keep);
    if let Some(w) = mine {
        let up = raise(s, ctx.bot_id, w).await == Ok(true);
        // something is opened there next: that it was in front already says nothing of what comes
        s.take_there(ctx.bot_id);
        if up {
            return Plan {
                tab_of: Some(w.id),
                before,
            };
        }
    }
    s.pages().make_room(ctx);
    let before = if s.shut_over().await {
        s.backend.windows().await
    } else {
        before
    };
    Plan {
        before,
        tab_of: None,
    }
}

/// The page to keep was opened: its window is in front, also where the desktop leaves a new one behind.
pub(crate) async fn show(s: &Screen, ctx: &ToolContext, plan: &Plan) {
    let _ = new_window(s, ctx.bot_id, &plan.before).await;
}

/// The page was opened as `act` says: the window it is in, when that became this turn's own just now. A window is
/// the Bot's only when it was not there before and holds nothing but the page.
pub(crate) async fn claim(
    s: &Screen,
    ctx: &ToolContext,
    plan: Plan,
    act: &Act,
) -> Option<WindowInfo> {
    if let Some(id) = plan.tab_of {
        s.pages().another_page(id);
        return None;
    }
    let mut before = plan.before;
    // a browser that was not running may first bring back the tabs the person had, with the page as one more of them:
    // the page is then opened again, now that the browser runs
    for _ in 0..2 {
        let new = new_window(s, ctx.bot_id, &before).await?;
        let running = before.iter().any(|w| w.app == new.app);
        let place = if running {
            Place::Alone
        } else {
            place(s).await
        };
        match place {
            Place::Alone => {
                s.pages().add(ctx, new.id);
                return Some(new);
            }
            Place::Among if press(s, CLOSE_TAB).await => {}
            _ => return None,
        }
        before = s.backend.windows().await;
        s.backend.act(act.clone()).await.ok()?;
    }
    None
}

/// Bring `window` to the front; the window as it is then, when it is there. By its number: a page that loads has
/// another title every moment.
pub(super) async fn bring(s: &Screen, bot: i64, window: &WindowInfo) -> Option<WindowInfo> {
    let sent = raise(s, bot, window).await;
    s.take_there(bot);
    sent.ok()?;
    let now = s.backend.windows().await;
    now.into_iter().find(|w| w.id == window.id && w.active)
}

/// The browser window in front that was not there `before`, once it shows. One that shows without coming to the front
/// (a desktop may leave a new window behind the one in use) is brought there: the next step would go to another.
async fn new_window(s: &Screen, bot: i64, before: &[WindowInfo]) -> Option<WindowInfo> {
    if before.len() >= FULL_LIST {
        return None;
    }
    let end = Instant::now() + s.paced(50, SHOWS);
    let mut behind: Option<Instant> = None;
    loop {
        let now = s.backend.windows().await;
        let new = || {
            let new = |w: &&WindowInfo| is_browser(&w.app) && !before.iter().any(|b| b.id == w.id);
            now.iter().filter(new)
        };
        if let Some(front) = new().find(|w| w.active) {
            return Some(front.clone());
        }
        let late = Instant::now() >= end;
        if let [one] = new().collect::<Vec<_>>().as_slice() {
            let since = *behind.get_or_insert_with(Instant::now);
            if late || since.elapsed() >= s.paced(20, COMES_BY_ITSELF) {
                return bring(s, bot, one).await;
            }
        }
        if now.is_empty() || late {
            return None;
        }
        tokio::time::sleep(LOOK_EVERY).await;
    }
}

async fn title(s: &Screen) -> Option<String> {
    s.front().await.ok().map(|f| f.title)
}

async fn press(s: &Screen, combo: &str) -> bool {
    let combo = combo.to_owned();
    let sent = s.backend.act(Act::Key { combo }).await.is_ok();
    tokio::time::sleep(s.paced(5, Duration::from_millis(400))).await;
    sent
}

/// Where the page in front is.
#[derive(Debug, PartialEq, Eq)]
enum Place {
    /// It is the only tab of its window.
    Alone,
    /// There are other tabs, and the page is the one in front.
    Among,
    /// It cannot be told: nothing is closed.
    Unsure,
}

/// Whether the page in front has its window to itself: the next tab is then itself.
async fn place(s: &Screen) -> Place {
    // a page's own title takes the place of its address once it has loaded
    let end = Instant::now() + s.paced(25, Duration::from_secs(2));
    let mut page = title(s).await;
    loop {
        tokio::time::sleep(s.paced(5, Duration::from_millis(400))).await;
        let now = title(s).await;
        if now == page || Instant::now() >= end {
            break;
        }
        page = now;
    }
    if page.is_none() || !press(s, "ctrl+tab").await {
        return Place::Unsure;
    }
    if title(s).await == page {
        return Place::Alone;
    }
    if press(s, "ctrl+shift+tab").await && title(s).await == page {
        return Place::Among;
    }
    Place::Unsure
}
