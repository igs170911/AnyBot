//! Telling when the Bot is going round in circles (FR-loop-9), and what to
//! ask the model when it is.

use anybot_provider::{Message, Request, Role, Thinking};
use serde_json::Value;

/// Remembers the latest calls and errors.
#[derive(Debug)]
pub(crate) struct Tracker {
    n: usize,
    /// Each call as its name and arguments with sorted keys, and whether it
    /// only reads.
    calls: Vec<(String, bool)>,
    errors: Vec<String>,
    /// Consecutive failed calls regardless of whether their error messages match.
    any_errors: usize,
    /// The model was already told about the repeats going on now.
    nudged: bool,
    /// The model was already told to change its way for the repeats going on now (#564).
    changed: bool,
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
            errors: Vec::new(),
            any_errors: 0,
            nudged: false,
            changed: false,
        }
    }

    /// How many times in a row the newest calls were this very call (0 when the newest is another).
    pub(crate) fn repeats(&self, name: &str, args: &str) -> usize {
        let key = format!("{name}\u{0}{}", canonical(args));
        match self.calls.last() {
            Some((last, _)) if *last == key => run(&self.calls),
            _ => 0,
        }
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

    /// What being stuck calls for now, if it is stuck: a change of way the first time, the person after that.
    pub(crate) fn verdict(&mut self) -> Option<Stuck> {
        let why = self.stuck()?;
        if self.changed {
            return Some(Stuck::Ask(why));
        }
        self.changed = true;
        Some(Stuck::Change(why))
    }

    /// Specific pivot guidance for the detected stuck condition.
    pub(crate) fn change_hint(&self, why: &'static str) -> String {
        match why {
            "stuck_oscillating" => crate::words::STUCK_OSCILLATING.to_owned(),
            "stuck_consecutive_errors" if !self.errors.is_empty() => {
                crate::words::stuck_errors_change(&self.errors)
            }
            _ => crate::words::STUCK_CHANGE.to_owned(),
        }
    }

    /// One call and what came of it: `error` is the failure text, if it
    /// failed; `read` says the tool only reads (files, a search).
    pub(crate) fn record(&mut self, name: &str, args: &str, error: Option<&str>, read: bool) {
        self.calls
            .push((format!("{name}\u{0}{}", canonical(args)), read));
        match error {
            Some(e) => {
                self.errors.push(format!("{name}: {}", first_line(e)));
                self.any_errors += 1;
            }
            None => {
                self.errors.clear();
                self.any_errors = 0;
            }
        }
        let keep_calls = self.n.max(4);
        if self.calls.len() > keep_calls {
            self.calls.remove(0);
        }
        let keep_errors = self.n.saturating_add(1);
        if self.errors.len() > keep_errors {
            self.errors.remove(0);
        }
        if run(&self.calls) < 2 && !self.oscillating() && self.any_errors < 2 {
            self.nudged = false;
            self.changed = false;
        }
    }

    /// Whether the newest four calls alternate between the exact same two calls (A, B, A, B).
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
        a1 == a2 && b1 == b2 && a2 != b2
    }

    /// Why it counts as stuck, if it does: the same call `n` times in a row,
    /// alternating between the same two calls, the same error `n` times in a row,
    /// or `n + 1` consecutive errors even when their messages differ.
    pub(crate) fn stuck(&self) -> Option<&'static str> {
        if run(&self.calls) >= self.n {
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
        let said = if run(&self.calls) >= at {
            crate::words::NUDGE_SAME_CALL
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
        self.errors.clear();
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
    }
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
mod tests {
    use super::{Stuck, Tracker};

    // INV-early-3
    #[test]
    fn a_call_being_written_may_repeat_only_the_newest_call_that_goes_the_same_way() {
        let mut t = Tracker::new(3);
        let partial = serde_json::json!({ "action": "batch", "steps": [{ "n": 1 }] });
        assert!(!t.may_repeat("computer", &partial));
        t.record("computer", r#"{"action":"screenshot"}"#, None, false);
        assert!(!t.may_repeat("computer", &partial));
        t.record(
            "computer",
            r#"{"steps":[{"n":1},{"n":2}],"action":"batch"}"#,
            None,
            false,
        );
        assert!(t.may_repeat("computer", &partial));
        assert!(!t.may_repeat("other", &partial));
    }

    // FR-loop-9
    #[test]
    fn the_same_call_in_another_key_order_counts_as_the_same() {
        let mut t = Tracker::new(3);
        t.record("shell", r#"{"a":1,"b":{"x":1,"y":2}}"#, None, false);
        t.record("shell", r#"{"b":{"y":2,"x":1},"a":1}"#, None, false);
        assert!(t.nudge().is_some(), "two in a row: a reminder first");
        assert!(t.nudge().is_none(), "only once");
        assert!(t.stuck().is_none());
        t.record("shell", r#"{"a":1,"b":{"x":1,"y":2}}"#, None, false);
        assert_eq!(t.stuck(), Some("stuck_same_call"));
    }

    #[test]
    fn reads_are_reminded_sooner_than_other_calls() {
        let mut t = Tracker::new(5);
        t.record("shell", "{}", None, false);
        t.record("shell", "{}", None, false);
        t.record("shell", "{}", None, false);
        assert!(t.nudge().is_none());
        t.record("shell", "{}", None, false);
        assert!(t.nudge().is_some());
        let mut r = Tracker::new(5);
        r.record("read_file", "{}", None, true);
        r.record("read_file", "{}", None, true);
        assert!(r.nudge().is_some());
    }

    #[test]
    fn a_new_run_of_repeats_is_reminded_again() {
        let mut t = Tracker::new(3);
        t.record("a", "{}", Some("boom"), false);
        t.record("b", "{}", Some("boom"), false);
        assert!(t.nudge().is_none(), "different tools: not the same error");
        t.record("b", "{\"x\":1}", Some("boom"), false);
        assert_eq!(t.nudge(), Some(crate::words::NUDGE_SAME_ERROR));
        t.record("c", "{}", None, false);
        t.record("d", "{}", None, false);
        t.record("d", "{}", None, false);
        assert_eq!(t.nudge(), Some(crate::words::NUDGE_SAME_CALL));
    }

    // FR-loop-9
    #[test]
    fn stuck_means_change_the_way_first_and_the_person_only_after_that() {
        let mut t = Tracker::new(3);
        for _ in 0..3 {
            t.record("computer", r#"{"action":"click","id":4}"#, None, false);
        }
        assert!(t.refuses("computer", r#"{"id":4,"action":"click"}"#));
        assert!(!t.refuses("computer", r#"{"action":"click","id":5}"#));
        assert_eq!(t.verdict(), Some(Stuck::Change("stuck_same_call")));
        // the same again (refused, so an error now): the person is asked
        t.record(
            "computer",
            r#"{"action":"click","id":4}"#,
            Some("refused"),
            false,
        );
        assert_eq!(t.verdict(), Some(Stuck::Ask("stuck_same_call")));
        // another way breaks the run: the next time it is a change of way again
        t.record("computer", r#"{"action":"key","key":"Tab"}"#, None, false);
        assert_eq!(t.verdict(), None);
        for _ in 0..3 {
            t.record("shell", "{}", None, false);
        }
        assert_eq!(t.verdict(), Some(Stuck::Change("stuck_same_call")));
    }

    // FR-loop-9
    #[test]
    fn consecutive_different_errors_trigger_change_before_asking_the_person() {
        let mut t = Tracker::new(3);
        t.record("computer", r#"{"name":"A"}"#, Some("not found: A"), false);
        t.record("computer", r#"{"name":"B"}"#, Some("not found: B"), false);
        t.record("computer", r#"{"name":"C"}"#, Some("not found: C"), false);
        assert_eq!(t.verdict(), None);
        t.record("computer", r#"{"name":"D"}"#, Some("not found: D"), false);
        assert_eq!(t.verdict(), Some(Stuck::Change("stuck_consecutive_errors")));
        let hint = t.change_hint("stuck_consecutive_errors");
        assert!(hint.contains("not found: A") && hint.contains("not found: D"));
        // another error without recovery asks the person
        t.record("computer", r#"{"name":"E"}"#, Some("not found: E"), false);
        assert_eq!(t.verdict(), Some(Stuck::Ask("stuck_consecutive_errors")));
        // a successful call resets consecutive error tracking
        t.record("computer", r#"{"action":"key","key":"F2"}"#, None, false);
        assert_eq!(t.verdict(), None);
    }

    // FR-loop-9
    #[test]
    fn oscillating_between_two_calls_triggers_change_before_asking() {
        let mut t = Tracker::new(3);
        t.record("computer", r#"{"name":"Back"}"#, None, false);
        t.record("computer", r#"{"name":"Reload"}"#, None, false);
        t.record("computer", r#"{"name":"Back"}"#, None, false);
        assert_eq!(t.verdict(), None);
        t.record("computer", r#"{"name":"Reload"}"#, None, false);
        assert_eq!(t.verdict(), Some(Stuck::Change("stuck_oscillating")));
        assert_eq!(
            t.change_hint("stuck_oscillating"),
            crate::words::STUCK_OSCILLATING
        );
        // continuing the cycle asks the person
        t.record("computer", r#"{"name":"Back"}"#, None, false);
        assert_eq!(t.verdict(), Some(Stuck::Ask("stuck_oscillating")));
        // breaking out of the cycle resets
        t.record("shell", r#"{"cmd":"ls"}"#, None, false);
        assert_eq!(t.verdict(), None);
    }
}
