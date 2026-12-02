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
    /// The model was already told about the repeats going on now.
    nudged: bool,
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
            nudged: false,
        }
    }

    /// One call and what came of it: `error` is the failure text, if it
    /// failed; `read` says the tool only reads (files, a search).
    pub(crate) fn record(&mut self, name: &str, args: &str, error: Option<&str>, read: bool) {
        self.calls
            .push((format!("{name}\u{0}{}", canonical(args)), read));
        match error {
            Some(e) => self.errors.push(format!("{name}: {}", first_line(e))),
            None => self.errors.clear(),
        }
        let keep = self.n;
        if self.calls.len() > keep {
            self.calls.remove(0);
        }
        if self.errors.len() > keep {
            self.errors.remove(0);
        }
        if run(&self.calls) < 2 && run(&self.errors) < 2 {
            self.nudged = false;
        }
    }

    /// Why it counts as stuck, if it does: the same call `n` times in a row,
    /// or the same kind of error `n` times in a row.
    pub(crate) fn stuck(&self) -> Option<&'static str> {
        if run(&self.calls) >= self.n {
            Some("stuck_same_call")
        } else if run(&self.errors) >= self.n {
            Some("stuck_same_error")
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
        self.nudged = false;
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
    use super::Tracker;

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
}
