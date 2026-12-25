//! The jobs the person is showing the Bot now, one a conversation: what they do in the live view of the Bot's
//! browser or of this computer's screen is looked at just before it is done, and written down.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anybot_screen::Lookout;
use anybot_skills::show::{Show, Step};
use anybot_store::Redactor;
use anybot_tools::{Field, Spot};
use serde_json::Value;

use crate::state::AppState;

/// A showing nobody finished is forgotten after this.
const KEEP: Duration = Duration::from_secs(60 * 60);
/// A press that comes up further away than this, in page pixels, was a drag.
const DRAG: f64 = 12.0;

/// Where a job is shown.
#[derive(Debug, Clone)]
pub(crate) enum On {
    Browser,
    /// The screen of this computer, looked at by the lookout.
    Screen(Arc<Lookout>),
}

struct Entry {
    on: On,
    show: Show,
    /// Where the button went down.
    down: Option<(f64, f64)>,
    since: Instant,
    /// The field of the screen that text goes to, once it was looked at and nothing but text was typed since.
    typing: Option<Spot>,
    /// Text typed since that look. It is written down when the next look says it still went to that field.
    unsure: String,
    /// One at a time finds out where the text went, so the steps stay in order.
    order: Arc<tokio::sync::Mutex<()>>,
}

impl Entry {
    fn new(on: On) -> Self {
        Self {
            on,
            show: Show::default(),
            down: None,
            since: Instant::now(),
            typing: None,
            unsure: String::new(),
            order: Arc::default(),
        }
    }

    /// `text` was typed while the field was `typing`, and `now` has the keyboard after it: written down only when
    /// that is the same field, else nobody knows how much of it went into which (INV-show-1). The title of its
    /// window may be another one: an editor marks what is not saved there.
    fn sure(&mut self, typing: &Spot, now: &Spot, text: &str) {
        let same = (&typing.role, &typing.name, typing.field) == (&now.role, &now.name, now.field);
        let mut to = typing.clone();
        if !same {
            to.field = Field::Unknown;
            // none of it is kept, also not what the step had so far
            self.show.hide(typing);
            self.typing = None;
        }
        for c in text.chars() {
            if c == BACK {
                self.show.key(&to, "Backspace", &[]);
            } else {
                self.show.typed(&to, c.encode_utf8(&mut [0; 4]));
            }
        }
    }
}

/// A Backspace among the typed text.
const BACK: char = '\u{8}';

/// What `input` adds to the text of a field, when it does nothing else.
fn adds(input: &Value) -> Option<String> {
    match text(input, "type") {
        "text" => {
            let t = text(input, "text");
            // a line break or a tab may go on to another field
            (!t.is_empty() && !t.contains(char::is_control)).then(|| t.to_owned())
        }
        "key" if text(input, "key") == "Backspace" => {
            let plain = input["mods"].as_array().is_none_or(Vec::is_empty);
            plain.then(|| BACK.to_string())
        }
        _ => None,
    }
}

/// Every showing on its way, by conversation.
#[derive(Clone, Default)]
pub(crate) struct Shows(Arc<Mutex<HashMap<i64, Entry>>>);

impl std::fmt::Debug for Shows {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shows").finish_non_exhaustive()
    }
}

/// What was seen of an input before it was done.
pub(crate) enum Before {
    Pressed(Spot),
    CameUp(Spot),
    Keyboard(Spot),
    /// More text for the field of the screen that had the last one.
    More(String),
    Toolbar,
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

fn point(v: &Value) -> Option<(f64, f64)> {
    Some((v["x"].as_f64()?, v["y"].as_f64()?))
}

impl Shows {
    fn all(&self) -> std::sync::MutexGuard<'_, HashMap<i64, Entry>> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|_, e| e.since.elapsed() < KEEP);
        all
    }

    /// Start to write down what is done in `thread`, in place of an earlier showing.
    pub fn start(&self, thread: i64, on: On) {
        self.all().insert(thread, Entry::new(on));
    }

    /// Forget the showing of `thread`.
    pub fn drop_of(&self, thread: i64) {
        self.all().remove(&thread);
    }

    /// The steps shown in `thread` so far, with no saved secret or card number in them, and whether there were
    /// too many.
    pub async fn of(&self, state: &AppState, thread: i64) -> Option<(Vec<Step>, bool)> {
        self.settle(thread).await;
        let (mut steps, full) = {
            let all = self.all();
            let e = all.get(&thread)?;
            (e.show.steps().to_vec(), e.show.full())
        };
        let hide = state.vault().redactor(state.db()).await.ok();
        for s in &mut steps {
            clean(s, hide.as_deref());
        }
        Some((steps, full))
    }

    fn on_browser(&self, thread: i64) -> bool {
        self.all()
            .get(&thread)
            .is_some_and(|e| matches!(e.on, On::Browser))
    }

    fn lookout(&self, thread: i64) -> Option<Arc<Lookout>> {
        match &self.all().get(&thread)?.on {
            On::Screen(l) => Some(l.clone()),
            On::Browser => None,
        }
    }

    /// Find out where the text typed since the last look went. Also tells the lookout that somebody follows.
    async fn settle(&self, thread: i64) {
        let Some(look) = self.lookout(thread) else {
            return;
        };
        look.wanted();
        let Some(order) = self.all().get(&thread).map(|e| e.order.clone()) else {
            return;
        };
        let _one = order.lock().await;
        let taken = self.all().get_mut(&thread).and_then(|e| {
            let typing = e.typing.clone().filter(|_| !e.unsure.is_empty())?;
            Some((typing, std::mem::take(&mut e.unsure)))
        });
        if let Some((typing, typed)) = taken {
            let now = look.focused().await;
            self.write(thread, |e| e.sure(&typing, &now, &typed));
        }
    }

    /// Whether the text goes on into the field of the text before it.
    fn goes_on(&self, thread: i64) -> bool {
        let all = self.all();
        all.get(&thread).is_some_and(|e| e.typing.is_some())
    }

    /// Whether a button that comes up at `at` ends a drag.
    fn dragged(&self, thread: i64, at: Option<(f64, f64)>) -> bool {
        let down = self.all().get(&thread).and_then(|e| e.down);
        matches!((down, at), (Some(a), Some(b)) if (a.0 - b.0).hypot(a.1 - b.1) > DRAG)
    }

    fn write(&self, thread: i64, f: impl FnOnce(&mut Entry)) {
        if let Some(e) = self.all().get_mut(&thread) {
            f(e);
        }
    }

    /// Look at what `input` is about to be done to in the tab of `thread`; `None` when it is nothing to write down.
    pub async fn before_browser(
        &self,
        state: &AppState,
        thread: i64,
        input: &Value,
    ) -> Option<Before> {
        if !self.on_browser(thread) {
            return None;
        }
        let at = point(input);
        let tab = state.browser();
        let before = match text(input, "type") {
            "down" => Before::Pressed(tab.spot(thread, at).await),
            "up" if self.dragged(thread, at) => Before::CameUp(tab.spot(thread, at).await),
            "text" | "key" => Before::Keyboard(tab.spot(thread, None).await),
            "nav" | "tab" => Before::Toolbar,
            _ => return None,
        };
        Some(before)
    }

    /// The same on this computer's screen, for the conversation it is seen in. Text that goes on into the same
    /// field does not wait for a look: where it went is found out after.
    pub async fn before_screen(&self, thread: Option<i64>, input: &Value) -> Option<Before> {
        let thread = thread?;
        let look = self.lookout(thread)?;
        let more = adds(input);
        if let Some(more) = more.clone().filter(|_| self.goes_on(thread)) {
            return Some(Before::More(more));
        }
        if matches!(text(input, "type"), "down" | "up" | "text" | "key") {
            self.settle(thread).await;
        }
        let before = match text(input, "type") {
            "down" => Before::Pressed(look.pressed(input).await),
            "up" if self.dragged(thread, point(input)) => Before::CameUp(look.pressed(input).await),
            "text" | "key" => Before::Keyboard(look.focused().await),
            _ => return None,
        };
        let field = match &before {
            Before::Keyboard(spot) if more.is_some() && spot.field != Field::None => {
                Some(spot.clone())
            }
            _ => None,
        };
        self.write(thread, |e| e.typing = field);
        Some(before)
    }

    /// `input` was done: write it down.
    pub async fn done(&self, state: &AppState, thread: i64, input: &Value, before: Before) {
        let typed = matches!(before, Before::Keyboard(_)) && text(input, "key") != "Enter";
        self.write(thread, |e| note(e, input, before));
        if let Some(look) = self.lookout(thread) {
            look.acted();
        }
        // the page says best what a field holds after a key
        if typed && self.on_browser(thread) {
            let now = state.browser().spot(thread, None).await;
            self.write(thread, |e| e.show.holds(&now));
        }
    }
}

fn note(e: &mut Entry, input: &Value, before: Before) {
    match before {
        Before::Pressed(spot) => {
            e.down = point(input);
            let count = input["count"].as_u64().unwrap_or(1);
            e.show
                .pressed(&spot, text(input, "button") == "right", count);
        }
        Before::CameUp(spot) => {
            e.down = None;
            e.show.dragged(&spot);
        }
        Before::Keyboard(spot) if text(input, "type") == "text" => {
            e.show.typed(&spot, text(input, "text"));
        }
        // a key for the desktop's own input method: the words it makes are not known from it
        Before::Keyboard(spot) if input["there"].as_bool() == Some(true) => {
            if text(input, "key").chars().count() == 1 {
                e.show.typed(&spot, "");
                e.show.hide(&spot);
            }
        }
        Before::Keyboard(spot) => {
            let mods: Vec<String> = input["mods"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|m| m.as_str().map(str::to_owned))
                .collect();
            e.show.key(&spot, text(input, "key"), &mods);
        }
        Before::More(typed) => e.unsure.push_str(&typed),
        Before::Toolbar => {
            let act = match (text(input, "type"), text(input, "op")) {
                ("tab", "close") => "close_tab",
                ("tab", _) => "tab",
                (_, "go") => "open",
                (_, op) => op,
            };
            e.show.went(act, text(input, "url"));
        }
    }
}

/// Take saved secrets and card numbers out of a step.
fn clean(step: &mut Step, hide: Option<&Redactor>) {
    let shown = |t: &str| {
        let t = hide.map_or_else(|| t.to_owned(), |h| h.redact(t));
        anybot_screen::cover(&t, false)
    };
    for t in [&mut step.name, &mut step.to, &mut step.place] {
        *t = shown(t);
    }
    // when the saved secrets cannot be read, none can be told from other text
    step.hidden |= step.text.is_some() && hide.is_none();
    step.text = step
        .text
        .take()
        .filter(|_| hide.is_some())
        .map(|t| shown(&t));
}

#[cfg(test)]
mod tests;
