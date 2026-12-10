//! The output cap on OpenAI-compatible services (#686). Services disagree on
//! its name: most take `max_tokens`, newer OpenAI models want
//! `max_completion_tokens`, and some refuse both. The first refusal moves to
//! the next form and is remembered per service and model, like the thinking
//! level (`reasoning_effort`).

use serde_json::{Value, json};

/// How the cap is sent to one model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Cap {
    /// `max_tokens`: the usual form.
    Max(u32),
    /// `max_completion_tokens`: newer OpenAI models.
    Completion(u32),
    /// Nothing: the service takes neither.
    Off,
}

impl Cap {
    /// The remembered form, with the number lowered to `n` if that is less.
    pub(super) fn with_limit(self, n: u32) -> Self {
        match self {
            Cap::Max(m) => Cap::Max(m.min(n)),
            Cap::Completion(m) => Cap::Completion(m.min(n)),
            Cap::Off => Cap::Off,
        }
    }
}

/// What each `base|model` was found to take. Kept while the program runs.
static KNOWN: std::sync::Mutex<Vec<(String, Cap)>> = std::sync::Mutex::new(Vec::new());

fn key(base: &str, model: &str) -> String {
    format!("{}|{model}", base.trim_end_matches('/'))
}

pub(super) fn recall(base: &str, model: &str) -> Option<Cap> {
    let k = key(base, model);
    let all = KNOWN.lock().ok()?;
    all.iter().rev().find(|(n, _)| *n == k).map(|(_, c)| *c)
}

pub(super) fn remember(base: &str, model: &str, cap: Cap) {
    if let Ok(mut all) = KNOWN.lock() {
        all.push((key(base, model), cap));
    }
}

/// Put `cap` in the body, replacing whichever form it had.
pub(super) fn apply(body: &mut Value, cap: Cap) {
    let Some(map) = body.as_object_mut() else {
        return;
    };
    map.remove("max_tokens");
    map.remove("max_completion_tokens");
    match cap {
        Cap::Max(n) => map.insert("max_tokens".into(), json!(n)),
        Cap::Completion(n) => map.insert("max_completion_tokens".into(), json!(n)),
        Cap::Off => None,
    };
}

/// The cap the body now carries.
pub(super) fn current(body: &Value) -> Cap {
    if let Some(n) = body["max_tokens"].as_u64() {
        Cap::Max(u32::try_from(n).unwrap_or(u32::MAX))
    } else if let Some(n) = body["max_completion_tokens"].as_u64() {
        Cap::Completion(u32::try_from(n).unwrap_or(u32::MAX))
    } else {
        Cap::Off
    }
}

/// Whether a refusal (status 400/422, its `param` and message) is about the cap.
pub(crate) fn names_cap(param: Option<&str>, message: Option<&str>) -> bool {
    let named = |s: &str| s.contains("max_tokens") || s.contains("max_completion_tokens");
    param.is_some_and(named) || message.is_some_and(|m| named(&m.to_ascii_lowercase()))
}

/// What to try after a refusal of `cap`: a lower number when the message says
/// the number was too big for the model, else the next form.
pub(super) fn next(cap: Cap, said: &str) -> Cap {
    let (is_max, n) = match cap {
        Cap::Max(n) => (true, n),
        Cap::Completion(n) => (false, n),
        Cap::Off => return Cap::Off,
    };
    if is_limit(said)
        && let Some(lower) = numbers(said).filter(|v| *v > 0 && *v < n).max()
    {
        return if is_max {
            Cap::Max(lower)
        } else {
            Cap::Completion(lower)
        };
    }
    if is_max { Cap::Completion(n) } else { Cap::Off }
}

/// "max_tokens is too large: 32000. This model supports at most 16384 …"
fn is_limit(said: &str) -> bool {
    let s = said.to_ascii_lowercase();
    [
        "too large",
        "too high",
        "at most",
        "exceed",
        "less than or equal",
    ]
    .iter()
    .any(|w| s.contains(w))
}

fn numbers(said: &str) -> impl Iterator<Item = u32> + '_ {
    said.split(|c: char| !c.is_ascii_digit())
        .filter(|w| !w.is_empty())
        .filter_map(|w| w.parse().ok())
}
