//! The tool steps, the pause cards, the check of the goal and the resume list of a turn, projected
//! from its `tool.*`, `loop.*`, `goal.verdict` and `turn.ended` events.

use anybot_store::Event;
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use super::{Item, body};

/// What a turn's tool events add to its item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
pub struct LoopView {
    /// The tools called, in order.
    pub steps: Vec<StepItem>,
    /// The card the turn waits at, if it does.
    #[ts(optional = nullable)]
    pub card: Option<Card>,
    /// The tools of an interrupted turn.
    pub resume: Vec<ResumeTool>,
    /// The latest check of the goal or of /check this turn ran, if it ran one.
    #[ts(optional = nullable)]
    pub verdict: Option<GoalVerdict>,
}

/// What the independent check of a goal (or of /check) decided: one line under the answer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
pub struct GoalVerdict {
    /// `goal` or `check`.
    #[ts(type = "\"goal\" | \"check\"")]
    pub scope: String,
    pub passed: bool,
    /// What is still missing, one line each.
    pub gaps: Vec<String>,
    /// Which check of the turn it was (from 1).
    pub round: u32,
    /// Only the person can get it past what blocks it.
    pub needs_person: bool,
    /// The check gave no verdict.
    pub unclear: bool,
}

fn verdict_of(b: &Value) -> GoalVerdict {
    let flag = |k: &str| b.get(k).and_then(Value::as_bool) == Some(true);
    GoalVerdict {
        scope: text(b, "scope"),
        passed: flag("passed"),
        gaps: list(b, "gaps"),
        round: b
            .get("round")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(1),
        needs_person: flag("needs_person"),
        unclear: flag("unclear"),
    }
}

/// One tool the Bot called: a line under 「顯示步驟」.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "StepLine")]
pub struct StepItem {
    /// The call's id.
    pub id: String,
    /// The tool.
    pub name: String,
    /// The arguments.
    #[ts(type = "unknown")]
    pub args: Value,
    /// `waiting` (for the user's permission), `running`, `done`, `failed`,
    /// `denied` or `stopped`.
    #[ts(type = "ToolState")]
    pub state: String,
    /// What it returned, once it has.
    pub result: Option<String>,
    /// Whether `result` is only its start: a page of the conversation sends the start of a long
    /// result, and opening the step reads the rest.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub cut: Option<bool>,
    /// How the approval card was answered (`allow_once`, `deny_always`,
    /// `timeout`, …), if one was shown for this call.
    #[ts(optional = nullable)]
    pub decision: Option<String>,
    /// The output so far, while a command is still running.
    #[ts(optional = nullable)]
    pub live: Option<String>,
    /// More for the list to show (a diff), once it has finished.
    #[ts(type = "StepDetail | null", optional)]
    pub detail: Option<Value>,
    /// How long it took, in milliseconds.
    pub duration_ms: Option<u64>,
    /// Seq of the event that named the call.
    pub seq: u64,
    /// How much of the turn's text (UTF-16 units, as the page counts) was written when the call
    /// was made: what comes before is what the Bot said on the way, what comes after the last
    /// call is its answer.
    #[ts(optional)]
    pub at: Option<u64>,
}

/// A card the turn waits at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(rename = "LoopCard")]
pub enum Card {
    /// The step limit was reached.
    Limit {
        /// Steps done.
        steps: u64,
        /// The limit that was reached.
        limit: u64,
    },
    /// The Bot is going round in circles.
    Stuck {
        /// What counted as stuck.
        reason: String,
        /// Where it is stuck.
        summary: String,
        /// What it tried.
        tried: String,
        /// Why that did not work.
        why: String,
        /// Other ways to go on.
        methods: Vec<String>,
        /// What it needs from the user.
        need: String,
    },
    /// The permission gate asks whether a call may run: the body of the
    /// `gate.asked` event (what, where, why, the drafted rules).
    Approve(#[ts(type = "GateAskedBody")] Value),
    /// The Bot asks the user a question (`ask_user`, FR-chat-16).
    Ask {
        /// The call that asks.
        id: String,
        /// The question.
        question: String,
        /// Choices to click; the user may also type.
        choices: Vec<String>,
        /// When it stops waiting.
        deadline_ms: i64,
        /// The picture the card opens for the person (`browser`, `screen:<machine id>`), when the
        /// Bot hands a step over on it (#670).
        #[ts(optional = nullable)]
        show: Option<String>,
    },
}

/// A tool of an interrupted turn, for the 繼續 card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ResumeTool {
    /// The tool.
    pub name: String,
    /// `maybe` (it may have run), `not_run`, or `done`.
    #[ts(type = "\"maybe\" | \"not_run\" | \"done\"")]
    pub state: String,
}

fn text(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// A call started while the model was still writing it was recorded with what was written then; the step that names it
/// has the whole call.
fn whole_calls(steps: &mut [StepItem], step: &Value) -> bool {
    for c in step
        .get("calls")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(s) = steps.iter_mut().find(|s| s.id == text(c, "id")) {
            s.args = c.get("args").cloned().unwrap_or(Value::Null);
        }
    }
    // the event is the turn's own, not a step line's: not taken here
    false
}

/// Apply a loop event to the turn's item. `false` if it is not one.
pub(super) fn apply(item: &mut Item, e: &Event) -> bool {
    let Item::Bot {
        looped, text: said, ..
    } = item
    else {
        return false;
    };
    let LoopView {
        steps,
        card,
        resume,
        verdict,
    } = &mut **looped;
    let b = body(e);
    let id = text(&b, "id");
    match e.data.kind.as_str() {
        "step.model" => return whole_calls(steps, &b),
        "tool.call" => steps.push(StepItem {
            id,
            name: text(&b, "name"),
            args: b.get("args").cloned().unwrap_or(Value::Null),
            state: "waiting".into(),
            result: None,
            cut: None,
            decision: None,
            live: None,
            detail: None,
            duration_ms: None,
            seq: e.seq,
            at: Some(said.encode_utf16().count() as u64),
        }),
        "tool.progress" => {
            if let Some(s) = steps.iter_mut().find(|s| s.id == id) {
                if !text(&b, "text").is_empty() {
                    s.live = Some(text(&b, "text"));
                }
                // a tool that shows something while it runs (the Bot it asked)
                if let Some(d) = b.get("detail") {
                    s.detail = Some(d.clone());
                }
            }
        }
        "tool.started" => {
            if let Some(s) = steps.iter_mut().find(|s| s.id == id) {
                s.state = "running".into();
            }
        }
        "tool.finished" => {
            if let Some(s) = steps.iter_mut().find(|s| s.id == id) {
                s.state = text(&b, "outcome");
                s.result = Some(text(&b, "text"));
                // a result given again (a step id used twice) is whole until shortened again
                s.cut = None;
                s.live = None;
                s.detail = b.get("detail").cloned();
                s.duration_ms = b.get("duration_ms").and_then(Value::as_u64);
            }
        }
        "goal.verdict" => *verdict = Some(verdict_of(&b)),
        "loop.paused" => *card = card_of(&b),
        "loop.resolved" => *card = None,
        "gate.asked" => *card = Some(Card::Approve(b)),
        "gate.answered" => {
            *card = None;
            if let Some(s) = steps.iter_mut().find(|s| s.id == id) {
                s.decision = Some(text(&b, "choice"));
            }
        }
        "turn.ended" => {
            *card = None;
            *resume = resume_of(&b);
            for s in steps
                .iter_mut()
                .filter(|s| matches!(s.state.as_str(), "waiting" | "running"))
            {
                s.state = "stopped".into();
            }
        }
        _ => return false,
    }
    true
}

/// A list of strings of `v`.
fn list(v: &Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|m| m.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn card_of(b: &Value) -> Option<Card> {
    let n = |k: &str| b.get(k).and_then(Value::as_u64).unwrap_or(0);
    match b.get("kind").and_then(Value::as_str)? {
        "limit" => Some(Card::Limit {
            steps: n("steps"),
            limit: n("limit"),
        }),
        "stuck" => Some(Card::Stuck {
            reason: text(b, "reason"),
            summary: text(b, "summary"),
            tried: text(b, "tried"),
            why: text(b, "why"),
            methods: list(b, "methods"),
            need: text(b, "need"),
        }),
        "ask" => Some(Card::Ask {
            id: text(b, "id"),
            question: text(b, "question"),
            choices: list(b, "choices"),
            deadline_ms: b.get("deadline_ms").and_then(Value::as_i64).unwrap_or(0),
            show: b.get("show").and_then(Value::as_str).map(str::to_owned),
        }),
        _ => None,
    }
}

fn resume_of(b: &Value) -> Vec<ResumeTool> {
    b.get("resume")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|t| ResumeTool {
                    name: text(t, "name"),
                    state: text(t, "state"),
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "steps_tests.rs"]
mod tests;

/// The longest result a page of the conversation sends whole, in bytes; a longer one is sent as
/// its start, and opening the step reads it all.
pub const RESULT_PREVIEW: usize = 600;

impl LoopView {
    /// Keep only the start of each long result.
    pub fn shorten_results(&mut self) {
        for s in &mut self.steps {
            if let Some(r) = &mut s.result
                && r.len() > RESULT_PREVIEW
            {
                let mut end = RESULT_PREVIEW;
                while !r.is_char_boundary(end) {
                    end -= 1;
                }
                r.truncate(end);
                s.cut = Some(true);
            }
        }
    }
}
