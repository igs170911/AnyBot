//! Telling when the Bot is going round in circles (FR-loop-9), and what to
//! ask the model when it is.

use std::time::Instant;

use anybot_core::tool_error::{ToolErrorKind, classify};
use anybot_provider::{Message, Request, Role, Thinking, Tool};
use serde_json::Value;

mod message;

/// Remembers the latest calls and errors.
#[derive(Debug)]
pub(crate) struct Tracker {
    n: usize,
    /// Each call as its name and arguments with sorted keys, and whether it
    /// only reads.
    calls: Vec<(String, bool)>,
    /// What each of `calls` gave back (its hash): the same call with something new to show is getting on.
    gave: Vec<u64>,
    errors: Vec<String>,
    /// Classified error kinds corresponding to `errors`.
    error_kinds: Vec<ToolErrorKind>,
    /// Consecutive failed calls regardless of whether their error messages match.
    any_errors: usize,
    /// The model was already told about the repeats going on now.
    nudged: bool,
    /// The model was already told to change its way for the repeats going on now (#564).
    changed: bool,
    /// This turn already went on with a method of its own instead of asking the person.
    helped: bool,
    /// The calls an external agent wrote together.
    message: message::Message,
}

/// What being stuck calls for (#564, after the old AnyBot): the Bot changes its way first, and
/// only when that does not help either is the person asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stuck {
    /// Tell the model to try another way; the loop goes on.
    Change(&'static str),
    /// It changed nothing: the stuck card.
    Ask(&'static str),
}

/// What a call gave back.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Gave<'a> {
    pub text: &'a str,
    pub failed: bool,
    pub kind: Option<ToolErrorKind>,
}

/// So many times the repeats that count as stuck, the same call is too much whatever it gives.
const MANY: usize = 10;

fn hash_of(text: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(text, &mut h);
    std::hash::Hasher::finish(&h)
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or("").chars().take(80).collect()
}

/// The arguments with the keys of every object sorted, so the same call
/// written in another order counts as the same.
fn canonical(args: &str) -> String {
    fn sort(v: Value) -> Value {
        match v {
            Value::Object(m) => {
                let sorted: std::collections::BTreeMap<String, Value> =
                    m.into_iter().map(|(k, v)| (k, sort(v))).collect();
                Value::Object(sorted.into_iter().collect())
            }
            Value::Array(a) => Value::Array(a.into_iter().map(sort).collect()),
            other => other,
        }
    }
    serde_json::from_str::<Value>(args).map_or_else(|_| args.to_owned(), |v| sort(v).to_string())
}

/// How many of the newest entries are the same as the newest.
fn run<T: PartialEq>(list: &[T]) -> usize {
    let Some(last) = list.last() else { return 0 };
    list.iter().rev().take_while(|x| *x == last).count()
}

impl Tracker {
    /// Stuck after `n` repeats.
    pub(crate) fn new(n: usize) -> Self {
        Self {
            n: n.max(2),
            calls: Vec::new(),
            gave: Vec::new(),
            errors: Vec::new(),
            error_kinds: Vec::new(),
            any_errors: 0,
            nudged: false,
            changed: false,
            helped: false,
            message: message::Message::default(),
        }
    }

    /// An external agent's call comes in at `now`.
    pub(crate) fn comes(&mut self, now: Instant) {
        self.message.comes(now);
    }

    /// The external agent has the answer to its call, at `now`.
    pub(crate) fn answered(&mut self, now: Instant) {
        self.message.answered(now);
    }

    /// Whether the Bot may go on with its own idea: only the first time in a turn that this is asked.
    pub(crate) fn helps_itself(&mut self) -> bool {
        !std::mem::replace(&mut self.helped, true)
    }

    /// How many times in a row the newest calls were this very call (0 when the newest is another).
    pub(crate) fn repeats(&self, name: &str, args: &str) -> usize {
        let key = format!("{name}\u{0}{}", canonical(args));
        match self.calls.last() {
            Some((last, _)) if *last == key => self.same(),
            _ => 0,
        }
    }

    /// How many of the newest calls are the newest one again with nothing new to show for it.
    fn same(&self) -> usize {
        run(&self.calls).min(run(&self.gave))
    }

    /// Whether the call being written (`partial`: what is known of its arguments) may become the call the newest one
    /// was, so the repeat check cannot be done before it is complete.
    pub(crate) fn may_repeat(&self, name: &str, partial: &Value) -> bool {
        let Some((last, _)) = self.calls.last() else {
            return false;
        };
        let Some(args) = last
            .strip_prefix(name)
            .and_then(|r| r.strip_prefix('\u{0}'))
        else {
            return false;
        };
        serde_json::from_str::<Value>(args).map_or(true, |a| super::may_be_same(partial, &a))
    }

    /// Whether this call has been made so often in a row that it is not made again: the model must change its way.
    pub(crate) fn refuses(&self, name: &str, args: &str) -> bool {
        self.repeats(name, args) >= self.n
    }

    /// What being stuck calls for now, if it is stuck: a change of way the first time, the person after that, once the
    /// model has read that it is to change (INV-turn-11).
    pub(crate) fn verdict(&mut self) -> Option<Stuck> {
        let why = self.stuck()?;
        if self.changed {
            return self.message.has_read().then_some(Stuck::Ask(why));
        }
        self.changed = true;
        self.message.tells();
        Some(Stuck::Change(why))
    }

    /// Most recent structured error category when the recent failures share a clear signal.
    pub(crate) fn dominant_error_kind(&self) -> Option<ToolErrorKind> {
        self.error_kinds.last().copied()
    }

    /// Specific pivot guidance for the detected stuck condition.
    pub(crate) fn change_hint(&self, why: &'static str) -> String {
        match why {
            "stuck_oscillating" => crate::words::STUCK_OSCILLATING.to_owned(),
            "stuck_consecutive_errors" | "stuck_same_error" if !self.errors.is_empty() => {
                crate::words::stuck_errors_change(&self.errors, self.dominant_error_kind())
            }
            _ => crate::words::STUCK_CHANGE.to_owned(),
        }
    }

    /// One call and what came of it: `error` is the failure text, if it
    /// failed; `read` says the tool only reads (files, a search).
    pub(crate) fn record(&mut self, name: &str, args: &str, error: Option<&str>, read: bool) {
        let gave = Gave {
            text: error.unwrap_or(""),
            failed: error.is_some(),
            kind: None,
        };
        self.record_gave(name, args, gave, read);
    }

    /// Like [`Self::record`], with all the call gave back.
    pub(crate) fn record_gave(&mut self, name: &str, args: &str, gave: Gave<'_>, read: bool) {
        // a call that was refused for repeating was not made: it gave what the one before it did
        let again = self
            .refuses(name, args)
            .then(|| self.gave.last().copied())
            .flatten();
        self.gave.push(again.unwrap_or_else(|| hash_of(gave.text)));
        self.calls
            .push((format!("{name}\u{0}{}", canonical(args)), read));
        if gave.failed {
            // one mistake takes the calls written together with it along
            if self.message.fails() {
                let e = gave.text;
                let k = gave.kind.unwrap_or_else(|| classify("failed", e));
                self.errors.push(format!("{name}: {}", first_line(e)));
                self.error_kinds.push(k);
                self.any_errors += 1;
            }
        } else {
            self.errors.clear();
            self.error_kinds.clear();
            self.any_errors = 0;
        }
        let keep_calls = self.n.saturating_mul(MANY).max(4);
        if self.calls.len() > keep_calls {
            self.calls.remove(0);
            self.gave.remove(0);
        }
        let keep_errors = self.n.saturating_add(1);
        if self.errors.len() > keep_errors {
            self.errors.remove(0);
        }
        if self.error_kinds.len() > keep_errors {
            self.error_kinds.remove(0);
        }
        if self.same() < 2 && !self.oscillating() && self.any_errors < 2 {
            self.nudged = false;
            self.changed = false;
        }
    }

    /// Whether the newest four calls alternate between the exact same two calls (A, B, A, B), each with nothing new to
    /// show for it: a page scrolled and looked at closer, over and over, is being read.
    fn oscillating(&self) -> bool {
        let len = self.calls.len();
        if len < 4 {
            return false;
        }
        let (a1, b1, a2, b2) = (
            &self.calls[len - 4].0,
            &self.calls[len - 3].0,
            &self.calls[len - 2].0,
            &self.calls[len - 1].0,
        );
        let g = &self.gave[len - 4..];
        a1 == a2 && b1 == b2 && a2 != b2 && g[0] == g[2] && g[1] == g[3]
    }

    /// Why it counts as stuck, if it does: the same call `n` times in a row with the same to show for it
    /// ([`MANY`] times as often whatever it gives), alternating between the same two calls, the same error `n` times in a row,
    /// or `n + 1` consecutive errors even when their messages differ.
    pub(crate) fn stuck(&self) -> Option<&'static str> {
        if self.same() >= self.n || run(&self.calls) >= self.n.saturating_mul(MANY) {
            Some("stuck_same_call")
        } else if self.oscillating() {
            Some("stuck_oscillating")
        } else if run(&self.errors) >= self.n {
            Some("stuck_same_error")
        } else if self.any_errors >= self.n.saturating_add(1) {
            Some("stuck_consecutive_errors")
        } else {
            None
        }
    }

    /// The reminder to give before it counts as stuck, once per run of
    /// repeats: one repeat before the stuck card, and at the second time
    /// already for a call that only reads.
    pub(crate) fn nudge(&mut self) -> Option<&'static str> {
        if self.nudged || self.stuck().is_some() {
            return None;
        }
        let read = self.calls.last().is_some_and(|c| c.1);
        let at = if read { 2 } else { (self.n - 1).max(2) };
        let repeated_denied = self.error_kinds.last() == Some(&ToolErrorKind::PermissionDenied)
            && run(&self.error_kinds) >= 2;
        let said = if self.same() >= at {
            crate::words::NUDGE_SAME_CALL
        } else if repeated_denied {
            crate::words::NUDGE_PERMISSION_DENIED
        } else if run(&self.errors) >= (self.n - 1).max(2) {
            crate::words::NUDGE_SAME_ERROR
        } else {
            return None;
        };
        self.nudged = true;
        Some(said)
    }

    /// Forget what happened so far (after the user decided).
    pub(crate) fn reset(&mut self) {
        self.calls.clear();
        self.gave.clear();
        self.errors.clear();
        self.error_kinds.clear();
        self.any_errors = 0;
        self.nudged = false;
        self.changed = false;
    }
}

/// What the model wrote about being stuck.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Analysis {
    /// Where it is stuck.
    pub summary: String,
    /// What it tried.
    pub tried: String,
    /// Why that did not work.
    pub why: String,
    /// Two or three different ways to go on.
    pub methods: Vec<String>,
    /// What it needs from the user.
    pub need: String,
}

const ASK: &str = crate::words::STUCK_ASK;

/// The request that asks the model to think about being stuck: the
/// conversation so far, no tools.
pub(crate) fn analysis_request(model: &str, messages: &[Message]) -> Request {
    let mut messages = messages.to_vec();
    messages.push(Message::text(Role::User, ASK));
    Request {
        model: model.to_owned(),
        messages,
        tools: Vec::new(),
        thinking: Thinking::Fast,
        max_tokens: None,
        session: None,
        host: None,
        cwd: None,
        command: None,
    }
}

/// [`analysis_request`] as one more step of the turn: the same tools, session and thinking level
/// as a moment ago, so all of the conversation is still in the service's prompt cache.
pub(crate) fn analysis_in_turn(
    model: &str,
    messages: &[Message],
    tools: Vec<Tool>,
    thinking: Thinking,
    session: String,
) -> Request {
    Request {
        tools,
        thinking,
        session: Some(session),
        ..analysis_request(model, messages)
    }
}

/// The analysis in `text`, if it is the JSON asked for with something to show in it.
pub(crate) fn written_analysis(text: &str) -> Option<Analysis> {
    let json = text.get(text.find('{')?..=text.rfind('}')?)?;
    serde_json::from_str::<Value>(json).ok()?;
    let a = parse_analysis(text);
    (!a.summary.is_empty() || !a.methods.is_empty()).then_some(a)
}

/// Read the model's answer. Text that is not the JSON asked for becomes the
/// summary alone (the card then offers no methods).
pub(crate) fn parse_analysis(text: &str) -> Analysis {
    let parsed = text.find('{').zip(text.rfind('}')).and_then(|(a, b)| {
        let v: Value = serde_json::from_str(text.get(a..=b)?).ok()?;
        Some(v)
    });
    let Some(v) = parsed else {
        return Analysis {
            summary: text.trim().to_owned(),
            ..Analysis::default()
        };
    };
    let s = |k: &str| {
        v.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    Analysis {
        summary: s("summary"),
        tried: s("tried"),
        why: s("why"),
        methods: v
            .get("methods")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|m| m.as_str().map(str::to_owned))
                    .take(3)
                    .collect()
            })
            .unwrap_or_default(),
        need: s("need"),
    }
}

/// The words handed to the model after the user chose.
pub(crate) fn hint_for(method: Option<(usize, &str)>, teach: Option<&str>) -> String {
    match (method, teach) {
        (Some((i, m)), _) => {
            let letter = char::from(b'A' + u8::try_from(i.min(25)).unwrap_or(0));
            crate::words::hint_method(letter, m)
        }
        (None, Some(t)) => crate::words::hint_teach(t),
        (None, None) => crate::words::HINT_CONTINUE.to_owned(),
    }
}

#[cfg(test)]
mod tests;
