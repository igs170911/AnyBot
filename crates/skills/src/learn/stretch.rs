//! What a stretch of a conversation did, read from its events: what was said, the tools in order
//! and how they ended, and whether it is a finished job worth looking back at (M4-29).

use anybot_core::TaskAssessment;
use anybot_core::evolution::{LearnEligibility, LearnSignals, evaluate_learning};
use anybot_store::Event;
use serde_json::Value;

use crate::words;

/// The tools that do something on a computer, a page or a machine; the Bot's own memory, skills
/// and rules do not count (as in the old auto-learning).
pub const ACTING: &[&str] = &[
    "computer",
    "browser",
    "shell",
    "terminal",
    "use_machine",
    "edit_file",
];

/// How many acting steps that worked make a job worth looking back at.
pub const MIN_STEPS: usize = anybot_core::limits::LEARN_MIN_STEPS;
/// Minimum successful acting steps required to repair a skill after failure or correction.
pub const REPAIR_MIN_STEPS: usize = anybot_core::limits::LEARN_REPAIR_MIN_STEPS;
/// Longest piece of one message or tool text shown to the model, in characters.
const PIECE: usize = 1500;
/// Most of the conversation shown, in characters; the newest is kept.
const TALK: usize = 8000;
/// Longest arguments of one step shown, in characters.
const ARGS: usize = 240;
/// Most steps shown; the newest are kept.
const STEPS: usize = anybot_core::limits::LEARN_MAX_STEPS;

/// One tool the Bot used.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// The tool.
    pub name: String,
    /// What it was given.
    pub args: Value,
    /// `done`, `failed`, `denied` or `stopped`.
    pub outcome: String,
    /// What it answered (cut).
    pub text: String,
}

/// What to do with a stretch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// A finished job: ask the model.
    Learn,
    /// The job may go on in the next turn: look again then.
    Wait,
    /// Nothing to learn here: forget it.
    Drop,
}

/// A stretch of a conversation since the last look.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stretch {
    /// What the person and the Bot said, one line each.
    pub talk: Vec<String>,
    /// The tools in the order they ended.
    pub steps: Vec<Step>,
    /// How the last turn ended (`done`, `stopped`, `failed`, `interrupted`).
    pub last_end: Option<String>,
    /// Deterministic task assessment from the last `turn.ended` event, when present (INV-evo-2).
    pub last_assessment: Option<TaskAssessment>,
    /// The Bot offered a skill itself (`save_skill`).
    pub saved: bool,
    /// The skills it read with `use_skill`.
    pub used: Vec<String>,
    /// The last turn used an acting tool.
    pub last_turn_acted: bool,
    /// Number of user messages in this stretch (more than one implies follow-up/correction).
    pub user_messages: usize,
}

fn body(e: &Event) -> Value {
    serde_json::from_str(&e.data.body).unwrap_or(Value::Null)
}

fn cut(s: &str, n: usize) -> String {
    let mut out: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        out.push('…');
    }
    out
}

fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

/// Read a stretch from its events, oldest first.
pub fn read(events: &[Event]) -> Stretch {
    let mut s = Stretch::default();
    let mut calls: Vec<(String, Value)> = Vec::new();
    for e in events {
        let b = body(e);
        match e.data.kind.as_str() {
            "chat.user" | "text.done" => {
                let t = str_of(&b, "text").trim();
                if !t.is_empty() {
                    if e.data.kind == "chat.user" {
                        s.user_messages += 1;
                    }
                    let t = cut(t, PIECE);
                    s.talk.push(if e.data.kind == "chat.user" {
                        words::learn_user(&t)
                    } else {
                        words::learn_bot(&t)
                    });
                }
            }
            "turn.started" => s.last_turn_acted = false,
            "turn.ended" => {
                s.last_end = Some(str_of(&b, "reason").to_owned());
                s.last_assessment = b
                    .get("assessment")
                    .and_then(Value::as_str)
                    .and_then(TaskAssessment::parse);
            }
            "tool.call" => {
                let name = str_of(&b, "name");
                s.saved |= name == "save_skill";
                if name == "use_skill" {
                    let used = str_of(&b["args"], "name");
                    if !used.is_empty() {
                        s.used.push(used.to_owned());
                    }
                }
                calls.push((str_of(&b, "id").to_owned(), b["args"].clone()));
            }
            "tool.finished" => {
                let id = str_of(&b, "id");
                let args = calls
                    .iter()
                    .rfind(|c| c.0 == id)
                    .map_or(Value::Null, |c| c.1.clone());
                let step = Step {
                    name: str_of(&b, "name").to_owned(),
                    args,
                    outcome: str_of(&b, "outcome").to_owned(),
                    text: cut(str_of(&b, "text"), PIECE),
                };
                s.last_turn_acted |= ACTING.contains(&step.name.as_str());
                s.steps.push(step);
            }
            _ => {}
        }
    }
    s
}

impl Stretch {
    /// How many acting steps worked.
    pub fn acted(&self) -> usize {
        self.steps
            .iter()
            .filter(|s| s.outcome == "done" && ACTING.contains(&s.name.as_str()))
            .count()
    }

    /// Whether this stretch recovered from a tool failure/denial or multi-turn user correction.
    pub fn had_recovery(&self) -> bool {
        self.user_messages >= 2
            || self
                .steps
                .iter()
                .any(|s| matches!(s.outcome.as_str(), "failed" | "denied"))
    }

    /// Whether this stretch qualifies as a targeted repair of an already-used skill.
    pub fn is_repair(&self) -> bool {
        !self.used.is_empty() && self.had_recovery()
    }

    /// Whether to look back now, later or never (INV-evo-2, INV-evo-3).
    pub fn verdict(&self) -> Verdict {
        match evaluate_learning(&LearnSignals {
            end_reason: self.last_end.as_deref(),
            assessment: self.last_assessment,
            acted: self.acted(),
            min_steps: MIN_STEPS,
            repair_min_steps: REPAIR_MIN_STEPS,
            saved: self.saved,
            last_turn_acted: self.last_turn_acted,
            used_skill: !self.used.is_empty(),
            had_recovery: self.had_recovery(),
        }) {
            LearnEligibility::Learn => Verdict::Learn,
            LearnEligibility::Wait => Verdict::Wait,
            LearnEligibility::Drop => Verdict::Drop,
        }
    }

    /// The conversation for the model, the newest kept when long.
    pub fn talk_text(&self) -> String {
        let mut keep = Vec::new();
        let mut used = 0;
        for l in self.talk.iter().rev() {
            used += l.chars().count();
            if used > TALK && !keep.is_empty() {
                break;
            }
            keep.push(l.as_str());
        }
        keep.reverse();
        keep.join("\n\n")
    }

    /// The steps for the model, numbered, the newest kept when there are many.
    pub fn steps_text(&self) -> String {
        let skip = self.steps.len().saturating_sub(STEPS);
        self.steps
            .iter()
            .enumerate()
            .skip(skip)
            .map(|(i, s)| {
                let args = cut(&s.args.to_string(), ARGS);
                words::learn_step(i + 1, &s.name, &args, &s.outcome, &cut(&s.text, ARGS))
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The hosts of the addresses the steps went to, without `www.`, in the order first seen.
    pub fn hosts(&self) -> Vec<String> {
        let mut out = Vec::new();
        for s in &self.steps {
            walk(&s.args, &mut out);
        }
        out
    }
}

fn walk(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => {
            let host = url::Url::parse(s.trim())
                .ok()
                .filter(|u| matches!(u.scheme(), "http" | "https"))
                .and_then(|u| {
                    u.host_str()
                        .map(|h| h.trim_start_matches("www.").to_owned())
                });
            if let Some(h) = host
                && !out.contains(&h)
            {
                out.push(h);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
        Value::Object(m) => m.values().for_each(|x| walk(x, out)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn step(name: &str, outcome: &str) -> Step {
        Step {
            name: name.into(),
            args: json!({ "url": "https://www.a.example/x", "more": ["http://b.example", "ftp://c"] }),
            outcome: outcome.into(),
            text: "找不到按鈕".into(),
        }
    }

    // M4-29.1
    #[test]
    fn hosts_lose_www_and_steps_say_what_failed() {
        let mut s = Stretch::default();
        s.steps.push(step("browser", "failed"));
        let mut hosts = s.hosts();
        hosts.sort();
        assert_eq!(hosts, vec!["a.example".to_owned(), "b.example".to_owned()]);
        assert!(s.steps_text().contains("找不到按鈕"));
    }

    // M4-29.1
    #[test]
    fn only_acting_steps_that_worked_count() {
        let mut s = Stretch {
            last_end: Some("done".into()),
            last_turn_acted: true,
            ..Stretch::default()
        };
        for _ in 0..4 {
            s.steps.push(step("browser", "done"));
        }
        s.steps.push(step("use_skill", "done"));
        s.steps.push(step("computer", "failed"));
        assert_eq!((s.acted(), s.verdict()), (4, Verdict::Wait));
        s.steps.push(step("shell", "done"));
        assert_eq!(s.verdict(), Verdict::Learn);
        s.last_end = Some("stopped".into());
        assert_eq!(s.verdict(), Verdict::Wait);
    }

    // M4-29.1
    #[test]
    fn a_long_talk_keeps_the_newest() {
        let s = Stretch {
            talk: vec!["舊".repeat(TALK), "新".into()],
            ..Stretch::default()
        };
        assert_eq!(s.talk_text(), "新");
    }
}
