//! The trigger that watches a web page: which page, what on it counts, and
//! how often it is looked at.

use serde::{Deserialize, Serialize};

use super::{Graph, Kind, On};
use crate::error::Invalid;
use crate::schedule::{Freq, Rule};

/// The shortest time between two looks at a page, in minutes.
pub const WATCH_MIN_MINUTES: u32 = 15;

/// The page a workflow watches.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Watch {
    /// Its address, as the person typed it; empty while it is not filled in.
    #[serde(default)]
    pub url: String,
    /// Only the places with these words count; empty means the whole page.
    #[serde(default)]
    pub words: String,
}

impl Watch {
    /// The address to read; `None` while there is none that can be read.
    pub fn address(&self) -> Option<String> {
        let u = self.url.trim();
        if u.is_empty() || u.contains(char::is_whitespace) {
            return None;
        }
        let full = if u.contains("://") {
            u.to_owned()
        } else {
            format!("https://{u}")
        };
        let lower = full.to_lowercase();
        (lower.starts_with("https://") || lower.starts_with("http://")).then_some(full)
    }
}

/// What is wrong with how often a page is looked at.
pub(super) fn rule_problem(rule: Option<&Rule>) -> Option<Invalid> {
    let Some(r) = rule else {
        return Some(Invalid::RuleMissing);
    };
    if r.freq == Freq::Minutes && r.every < WATCH_MIN_MINUTES {
        return Some(Invalid::RuleTooOften(WATCH_MIN_MINUTES));
    }
    r.problem()
}

impl Graph {
    /// The page and how often to look, when the trigger watches one that can be read.
    pub fn watch(&self) -> Option<(&Watch, &Rule)> {
        match self.trigger().map(|n| &n.kind) {
            Some(Kind::Trigger {
                on: On::Watch,
                rule: Some(r),
                watch: Some(w),
            }) if w.address().is_some() => Some((w, r)),
            _ => None,
        }
    }

    /// The rule the timer follows: a schedule's, or how often a page is looked at.
    pub fn timed(&self) -> Option<&Rule> {
        self.schedule().or_else(|| self.watch().map(|(_, r)| r))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn graph(url: &str, minutes: u32) -> Graph {
        serde_json::from_value(json!({ "nodes": [
            { "id": 1, "type": "trigger", "on": "watch", "watch": { "url": url },
              "rule": { "freq": "minutes", "every": minutes } }
        ]}))
        .unwrap()
    }

    #[test]
    fn a_page_is_looked_at_only_once_its_address_can_be_read() {
        // the canvas saves while the address is still empty
        for url in ["", "  ", "two words", "ftp://a.com/x"] {
            let g = graph(url, 60);
            assert_eq!(g.check(), Ok(()), "{url}");
            assert!(g.timed().is_none(), "{url}");
        }
        let g = graph(" shop.example/item ", 60);
        let (w, _) = g.watch().unwrap();
        assert_eq!(w.address().as_deref(), Some("https://shop.example/item"));
        assert!(g.timed().is_some());
        // it is not a schedule: the calendar does not list every look
        assert!(g.schedule().is_none());
    }

    #[test]
    fn a_page_is_not_looked_at_more_often_than_every_fifteen_minutes() {
        let few = Err(Invalid::RuleTooOften(WATCH_MIN_MINUTES));
        assert_eq!(graph("https://a.com", 14).check(), few);
        assert_eq!(graph("https://a.com", 15).check(), Ok(()));
        let mut none = graph("https://a.com", 15);
        if let Kind::Trigger { rule, .. } = &mut none.nodes[0].kind {
            *rule = None;
        }
        assert_eq!(none.check(), Err(Invalid::RuleMissing));
    }
}
