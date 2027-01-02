//! Posting with the user's own login on the desktop (#685): the same protection the browser tool has (FR-br-16 to
//! FR-br-21; what is a repeat is `anybot_store::Repeat`). A click on a send word, or ctrl/cmd+Enter, while some field holds words (or the Bot just typed some) is
//! a send. Before it, the post log is asked whether this Bot (one Bot per account) already replied at this address;
//! after it, the screen is read again, and only a send the screen shows is written down. An address that cannot be
//! read means no check (a non-browser app is never blocked), and the result says so.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use anybot_store::{DESKTOP_PROFILE, NewBrowserPost, Repeat, ViewCtx, is_send_word};
use anybot_tools::ToolContext;

use crate::act::Hit;
use crate::backend::Element;
use crate::fill::{address, host_of};
use crate::post_words as pw;
use crate::screen::{Screen, Seen};
use crate::words;

pub(crate) mod whole;

/// How long a confirmed post is remembered when the setting is not there (days).
const KEEP_DAYS: i64 = 60;
const DAY_MS: i64 = 24 * 3600 * 1000;
/// How often the screen is read again while confirming.
const POLL: Duration = Duration::from_millis(300);
/// Characters of the words looked for on the screen after a send, and kept in the log.
const EXCERPT_CHARS: usize = 20;
const KEPT_CHARS: usize = 200;

/// A send waiting for the screen after it. An empty `key` means the address could not be read: nothing is checked.
#[derive(Debug, Clone, Default)]
pub(crate) struct Pending {
    key: String,
    site: String,
    text: String,
    field: Option<String>,
    /// The page is told by its window title (the address cannot be read): only the same words count as a repeat.
    by_title: bool,
    /// How many things that are not boxes already showed the words before the send (a box drawn as paragraphs).
    already_shown: usize,
}

/// Per Bot: the send in flight, and the last text typed (some browsers do not tell a field's text).
#[derive(Default)]
pub(crate) struct Posting {
    sending: Mutex<HashMap<i64, Pending>>,
    /// The last send the screen did not show, until its words are seen or something else is typed (INV-post-6).
    unsure: Mutex<HashMap<i64, Pending>>,
    drafts: Mutex<HashMap<i64, String>>,
    /// What was put into the boxes: only the whole of it is sent.
    pub(crate) whole: whole::Whole,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Posting {
    /// Remember the words `bot` typed, for a send that follows, when they went `into_a_box`: what is typed to find
    /// something is no draft ([`whole::Whole::put`] tells; INV-post-7).
    pub(crate) fn draft(&self, bot: i64, text: &str, into_a_box: bool) {
        if !into_a_box {
            return;
        }
        // words seen from now on may be these, in a box that is drawn as paragraphs
        lock(&self.unsure).remove(&bot);
        if !text.trim().is_empty() {
            lock(&self.drafts).insert(bot, text.to_owned());
        }
    }

    /// Discard an in-flight send when the underlying input action failed before sending.
    pub(crate) fn cancel(&self, bot: i64) {
        lock(&self.sending).remove(&bot);
    }

    #[cfg(test)]
    pub(crate) fn has_pending(&self, bot: i64) -> bool {
        lock(&self.sending).contains_key(&bot)
    }
}

/// Whether `e` takes what a person types, whatever it is for.
fn takes_text(e: &Element) -> bool {
    let role = e.role.to_lowercase();
    role == "text"
        || [
            "entry",
            "text field",
            "textfield",
            "text area",
            "textarea",
            "text box",
            "textbox",
            "edit",
        ]
        .iter()
        .any(|r| role.contains(r))
}

/// Whether `e` is a box a person types words into (not a password, a search box or the browser's address bar).
fn editable(e: &Element) -> bool {
    let role = e.role.to_lowercase();
    let name = e.name.trim().to_lowercase();
    takes_text(e)
        && !role.contains("password")
        && !role.contains("search")
        && !words::ADDRESS_BAR.iter().any(|w| name.contains(w))
        && !words::SEARCH_BOX.iter().any(|w| name.starts_with(w))
}

/// Whether a click on `hit` is on a send word.
pub(crate) fn clicks_send(hit: &Hit) -> bool {
    hit.el.as_ref().is_some_and(|e| is_send_word(&e.el.name))
}

/// Whether `combo` is Enter with ctrl or cmd (the send key of most comment boxes).
pub(crate) fn send_key(combo: &str) -> bool {
    use crate::keys::{CTRL, SUPER, parse_combo};
    // the way it is pressed counts, however it is written (`ctrl-Enter`)
    parse_combo(combo).is_some_and(|c| c.keysym == 0xff0d && c.mods & (CTRL | SUPER) != 0)
}

/// The box in front that holds the most words.
fn box_in(shot: &crate::backend::Shot) -> Option<&Element> {
    shot.elements
        .iter()
        .filter(|e| e.app == shot.front.program && editable(e) && !e.value.trim().is_empty())
        .max_by_key(|e| e.text().chars().count())
}

/// The words waiting to be sent, and the field that holds them: the longest value of a box in front, else what the
/// Bot typed last (only when the front window has an editable box or exposes no elements at all, so clicking "Reply" on
/// an inbox page with no input box is not mistaken for sending an earlier draft).
fn words_in(
    shot: &crate::backend::Shot,
    typed: Option<String>,
) -> Option<(String, Option<String>)> {
    if let Some(e) = box_in(shot) {
        return Some((e.value.clone(), Some(e.key.clone())));
    }
    let front = &shot.front.program;
    let front_els: Vec<&Element> = shot.elements.iter().filter(|e| e.app == *front).collect();
    let can_have_draft = front_els.is_empty() || front_els.iter().any(|e| editable(e));
    can_have_draft.then_some(typed).flatten().map(|t| (t, None))
}

fn tracking(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with("utm_")
        || matches!(
            n.as_str(),
            "fbclid" | "gclid" | "mc_cid" | "mc_eid" | "ref" | "ref_src"
        )
}

/// The article an address bar shows, in the shape the browser tool's log uses (`host/path?query`): no scheme,
/// `#fragment`, `www.`, trailing `/` or tracking parameters. Empty when it is not an address.
pub(crate) fn post_key(shown: &str) -> String {
    if host_of(shown).is_empty() {
        return String::new();
    }
    let rest = shown.trim();
    let rest = rest.split_once("://").map_or(rest, |(_, r)| r);
    let rest = rest.split('#').next().unwrap_or("");
    let (head, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (auth, path) = head.find('/').map_or((head, ""), |i| head.split_at(i));
    let auth = auth.rsplit('@').next().unwrap_or(auth).to_lowercase();
    let auth = auth.strip_prefix("www.").unwrap_or(&auth);
    let mut kept: Vec<&str> = query
        .split('&')
        .filter(|p| !p.is_empty() && !tracking(p.split('=').next().unwrap_or("")))
        .collect();
    kept.sort_unstable();
    let path = path.trim_end_matches('/');
    if kept.is_empty() {
        format!("{auth}{path}")
    } else {
        format!("{auth}{path}?{}", kept.join("&"))
    }
}

async fn keep_days(ctx: &ToolContext) -> i64 {
    let at = ViewCtx {
        bot: None,
        device: None,
    };
    match ctx.db.get_setting("browser.post_keep_days", at).await {
        Ok((v, _)) => v.as_i64().unwrap_or(KEEP_DAYS),
        Err(_) => KEEP_DAYS,
    }
}

fn now_ms() -> i64 {
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(d.as_millis()).unwrap_or(0)
}

/// Before a click or key that may send: if it is a send, refuse a repeat at the same address, else remember it for
/// [`after`]. Anything that is not a send passes untouched.
pub(crate) async fn before(
    s: &Screen,
    ctx: &ToolContext,
    seen: &Seen,
    sends: bool,
) -> Result<(), String> {
    let typed = lock(&s.posting().drafts).get(&ctx.bot_id).cloned();
    let Some((text, field)) = sends.then(|| words_in(&seen.shot, typed)).flatten() else {
        return Ok(());
    };
    let shown = address(&seen.shot);
    let front = &seen.shot.front;
    let (key, site, by_title) = match post_key(&shown) {
        k if !k.is_empty() => (k, host_of(&shown), false),
        // the address cannot be read (a driver that tells no field text): the page is known by its title
        _ if crate::native_act::is_browser(&front.program) && !front.title.trim().is_empty() => (
            format!("title:{}", front.title.trim()),
            front.program.clone(),
            true,
        ),
        _ => (String::new(), String::new(), false),
    };
    if !key.is_empty() {
        let days = keep_days(ctx).await;
        let repeat = Repeat::at(&key, &kept_text(&text), days);
        let slip = repeat.is_slip();
        match ctx.db.recent_desktop_post(ctx.bot_id, &key, repeat).await {
            Err(e) => return Err(pw::log_unreadable(&e.to_string())),
            Ok(Some(_)) if slip => return Err(anybot_store::JUST_SENT.to_owned()),
            Ok(Some(old)) => {
                let at = if by_title {
                    pw::by_title(front.title.trim())
                } else {
                    shown
                };
                return Err(pw::already_replied(
                    (now_ms() - old.created_ms) / DAY_MS,
                    &at,
                ));
            }
            Ok(None) => {}
        }
    }
    whole::check(&s.posting().whole, ctx, box_in(&seen.shot), &text).await?;
    let already_shown = shown_count(seen, &excerpt(&text));
    let p = Pending {
        key,
        site,
        text,
        field,
        by_title,
        already_shown,
    };
    lock(&s.posting().sending).insert(ctx.bot_id, p);
    Ok(())
}

fn kept_text(text: &str) -> String {
    text.chars().take(KEPT_CHARS).collect()
}

/// How many things nobody types into show `want`.
fn shown_count(seen: &Seen, want: &str) -> usize {
    if want.is_empty() {
        return 0;
    }
    let has = |e: &Element| e.name.contains(want) || e.value.contains(want);
    seen.shot
        .elements
        .iter()
        .filter(|e| !takes_text(e) && has(e))
        .count()
}

/// What the screen shows of the words after the send.
#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    /// The words are still in a box.
    Left,
    /// Shown as something posted, or the box they were in is empty.
    Sent,
    /// Nothing seen.
    Nothing,
}

fn excerpt(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .chars()
        .take(EXCERPT_CHARS)
        .collect()
}

fn judge(seen: &Seen, p: &Pending) -> Verdict {
    let want = excerpt(&p.text);
    if want.is_empty() {
        return Verdict::Nothing;
    }
    let els = &seen.shot.elements;
    if els.iter().any(|e| editable(e) && e.value.contains(&want)) {
        return Verdict::Left;
    }
    let shown = shown_count(seen, &want) > p.already_shown;
    let cleared = p
        .field
        .as_ref()
        .is_some_and(|k| els.iter().any(|e| e.key == *k && e.value.trim().is_empty()));
    if shown || cleared {
        Verdict::Sent
    } else {
        Verdict::Nothing
    }
}

async fn record(ctx: &ToolContext, p: &Pending) -> Result<(), String> {
    let row = NewBrowserPost {
        profile_id: DESKTOP_PROFILE,
        bot_id: ctx.bot_id,
        thread_id: ctx.thread_id,
        site: p.site.clone(),
        post_url: p.key.clone(),
        sent_url: String::new(),
        text: kept_text(&p.text),
    };
    let days = keep_days(ctx).await;
    ctx.db
        .record_browser_post(row, days)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Write the confirmed send `p` in the log, and say so.
async fn confirmed(s: &Screen, ctx: &ToolContext, p: &Pending) -> String {
    lock(&s.posting().drafts).remove(&ctx.bot_id);
    match record(ctx, p).await {
        Ok(()) if !p.by_title && !anybot_store::names_an_article(&p.key) => pw::sent_here(&p.key),
        Ok(()) => pw::sent_ok(&p.key, if p.by_title { pw::TITLE_ONLY } else { "" }),
        Err(e) => pw::log_failed(&e),
    }
}

/// The send that could not be confirmed when it was made, when `seen` shows its words on its page now (a long thread
/// shows a new reply only further down).
pub(crate) async fn seen_later(s: &Screen, ctx: &ToolContext, seen: &Seen) -> Option<String> {
    let p = lock(&s.posting().unsure).get(&ctx.bot_id).cloned()?;
    let there = post_key(&address(&seen.shot)) == p.key;
    if !there || judge(seen, &p) != Verdict::Sent {
        return None;
    }
    lock(&s.posting().unsure).remove(&ctx.bot_id);
    Some(confirmed(s, ctx, &p).await)
}

/// After the action: when it was a send, read the screen again (for the time the screen's pace allows), write a
/// confirmed send in the log, and say what happened. Returns the newest look and the line to add to the result.
pub(crate) async fn after(s: &Screen, ctx: &ToolContext, mut seen: Seen) -> (Seen, Option<String>) {
    let Some(mut p) = lock(&s.posting().sending).remove(&ctx.bot_id) else {
        let line = seen_later(s, ctx, &seen).await;
        return (seen, line);
    };
    if p.key.is_empty() {
        s.posting().whole.clear(ctx.bot_id);
        return (seen, Some(pw::NO_ADDRESS.to_owned()));
    }
    let end = Instant::now() + s.confirm_wait();
    let verdict = loop {
        let v = judge(&seen, &p);
        if v == Verdict::Sent || Instant::now() >= end {
            break v;
        }
        tokio::time::sleep(POLL).await;
        match s.settled().await {
            Ok(shot) => seen = s.see(ctx, shot).await,
            Err(_) => break v,
        }
    };
    if verdict != Verdict::Left {
        s.posting().whole.clear(ctx.bot_id);
    }
    let line = match verdict {
        Verdict::Left => pw::NOT_SENT.to_owned(),
        Verdict::Nothing => {
            // the box is gone and the words it drew with it: seen again, they are the post
            p.already_shown = p.already_shown.min(shown_count(&seen, &excerpt(&p.text)));
            p.field = None;
            lock(&s.posting().unsure).insert(ctx.bot_id, p);
            pw::UNCONFIRMED.to_owned()
        }
        Verdict::Sent => confirmed(s, ctx, &p).await,
    };
    (seen, Some(line))
}

#[cfg(test)]
mod tests;
