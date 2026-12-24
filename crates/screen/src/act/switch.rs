//! `open_app` for what is open already: a window named by its title, or the program's window this Bot worked in before,
//! is brought to the front instead of a second one being started (its page, its unsaved text were in the first). A
//! window of the program the Bot never worked in is the person's: only its title, said on purpose, goes there.

use std::time::{Duration, Instant};

use anybot_tools::ToolContext;

use crate::apps::fold;
use crate::backend::{App, WindowInfo};
use crate::native_act::is_browser;
use crate::screen::Screen;

/// How long a window is given to come to the front.
const RISE: Duration = Duration::from_secs(2);
/// The fewest letters by which part of a title names a window.
const PART: usize = 4;

/// Whether `window` is of the program called `name`.
fn of_program(window: &WindowInfo, name: &str) -> bool {
    let (app, want) = (fold(&window.app), fold(name));
    let part = want.chars().count() >= PART && app.contains(&want);
    !want.is_empty() && (app == want || part || (is_browser(name) && is_browser(&window.app)))
}

/// The window of `windows` that `name` means, `mine` saying whether the Bot worked in one before: the one with that
/// title, else the Bot's own of that program, else the only one whose title holds it.
pub(super) fn pick<'a>(
    name: &str,
    windows: &'a [WindowInfo],
    mine: impl Fn(&WindowInfo) -> bool,
) -> Option<&'a WindowInfo> {
    // AnyBot's own page is never gone to: nothing can be pressed there
    let open: Vec<&WindowInfo> = windows
        .iter()
        .filter(|w| {
            !crate::own::anybot_page(&App {
                program: w.app.clone(),
                title: w.title.clone(),
            })
        })
        .collect();
    let want = name.trim().to_lowercase();
    // a window titled just like its program ("Files") is named by the program, not by a title said on purpose
    let titled =
        |w: &&&WindowInfo| w.title.trim().to_lowercase() == want && fold(&w.app) != fold(name);
    if let Some(w) = open.iter().find(titled) {
        return Some(w);
    }
    if let Some(w) = open.iter().find(|w| of_program(w, name) && mine(w)) {
        return Some(w);
    }
    // the name of a program is in the title of its windows too: that is not a title said on purpose
    if want.chars().count() < PART || open.iter().any(|w| of_program(w, name)) || is_browser(name) {
        return None;
    }
    let part: Vec<&&WindowInfo> = open
        .iter()
        .filter(|w| w.title.to_lowercase().contains(&want))
        .collect();
    match part.as_slice() {
        [one] => Some(one),
        _ => None,
    }
}

/// The open window `name` means for this Bot.
pub(super) async fn open_window(s: &Screen, ctx: &ToolContext, name: &str) -> Option<WindowInfo> {
    let windows = s.backend.windows().await;
    s.note_windows(ctx.bot_id, &windows);
    pick(name, &windows, |w| s.worked_in(ctx.bot_id, w)).cloned()
}

/// Bring `window` to the front; whether it got there. One that is there already is left as it is, and no change is
/// what comes of that.
pub(super) async fn raise(s: &Screen, bot: i64, window: &WindowInfo) -> Result<bool, String> {
    let there = |f: &App| f.program == window.app && f.title == window.title;
    if window.active && there(&s.front().await?) {
        s.note_there(bot);
        return Ok(true);
    }
    let sent = s.backend.raise(window).await;
    if !sent.map_err(|e| crate::screen::said(&e))? {
        return Ok(false);
    }
    let end = Instant::now() + RISE;
    loop {
        if there(&s.front().await?) {
            return Ok(true);
        }
        if Instant::now() >= end {
            return Ok(false);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn w(id: i64, app: &str, title: &str) -> WindowInfo {
        WindowInfo {
            app: app.into(),
            title: title.into(),
            id,
            ..WindowInfo::default()
        }
    }

    fn open() -> Vec<WindowInfo> {
        vec![
            w(1, "Google-chrome", "Inbox - Google Chrome"),
            w(2, "Google-chrome", "Page B - Google Chrome"),
            w(3, "Mousepad", "notes.txt - Mousepad"),
            w(4, "Google-chrome", "AnyBot - Google Chrome"),
            w(5, "Files", "Files"),
        ]
    }

    fn got(name: &str, mine: &[i64]) -> Option<i64> {
        pick(name, &open(), |w| mine.contains(&w.id)).map(|w| w.id)
    }

    #[test]
    fn a_window_is_gone_back_to_by_its_title_or_by_the_program_the_bot_worked_in() {
        assert_eq!(got("Page B - Google Chrome", &[]), Some(2));
        assert_eq!(got("notes.txt", &[]), Some(3));
        assert_eq!(got("google-chrome", &[2]), Some(2));
        assert_eq!(got("chromium", &[2]), Some(2));
        assert_eq!(got("mousepad", &[3]), Some(3));
        assert_eq!(got("galculator", &[1, 2, 3]), None);
        assert_eq!(got("AnyBot - Google Chrome", &[4]), None);
    }

    proptest! {
        // INV-screen-10
        #[test]
        fn a_program_asked_for_never_takes_a_window_the_bot_did_not_work_in(
            name in prop_oneof![Just("google-chrome"), Just("chrome"), Just("browser"), Just("Mousepad"), Just("files"), Just("firefox")],
            mine in proptest::collection::vec(1i64..6, 0..3),
        ) {
            let picked = got(name, &mine);
            prop_assert!(picked.is_none_or(|id| mine.contains(&id) && id != 4), "{name} {picked:?}");
        }
    }
}
