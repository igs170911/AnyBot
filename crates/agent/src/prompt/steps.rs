//! Replaying a turn's tool steps, and what a summary or a collapse leaves of them.

use std::collections::{HashMap, HashSet};

use anybot_provider::{Message, Part, Role};
use anybot_store::Event;
use serde_json::Value;

/// What the message list is built for.
#[derive(Debug, Default, Clone, Copy)]
pub struct Replay<'a> {
    /// The model that will read it: Claude's thinking goes back only to the
    /// model that wrote it (FR-loop-15).
    pub model: Option<&'a str>,
    /// Say the date in this time zone (FR-set-14) with the first user message
    /// and again whenever a message is from another day; `None` says none. It
    /// is not in the system message, which stays the same for the whole
    /// conversation and so can be cached (#293).
    pub dated: Option<anybot_core::Zone>,
    /// The model can look up the activity log (`activity_search`): a
    /// summary says the details are still there.
    pub search: bool,
    /// The skill list of section ③ of the prompt (FR-loop-1); `None` or empty adds nothing.
    pub skills: Option<&'a str>,
    /// The notes that are always there (section ④ of FR-loop-1); `None` or empty adds nothing.
    pub memory: Option<&'a str>,
    /// The Bots this one may ask for help (`name: description`, one per line); `None` or empty adds nothing.
    pub bots: Option<&'a str>,
    /// The section about what is switched off for this Bot; `None` or empty adds nothing.
    pub closed: Option<&'a str>,
    /// The section on the project the conversation works in: it takes the place
    /// of the note on what the screen can draw. `None` works in no project.
    pub project: Option<&'a str>,
    /// Live voice chat turn: keep memory, omit tools/skills and heavy visual formatting.
    pub voice: bool,
}

/// Results longer than this are collapsed once they are old.
const COLLAPSE_OVER: usize = 200;

/// The note that stands in for a result that was collapsed.
pub(crate) fn collapsed_note(seq: u64) -> String {
    format!("（結果已收起，編號 #{seq}，需要時可以用 read_result 重讀）")
}

fn body(e: &Event) -> Value {
    serde_json::from_str(&e.data.body).unwrap_or(Value::Null)
}

fn text(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// A summary that replaces everything before `keep_from`.
pub(super) struct Summary {
    pub keep_from: u64,
    pub text: String,
    pub recent: Vec<String>,
    /// What was going on when it was written (#293).
    pub state: Option<String>,
}

impl Summary {
    /// The latest `context.summary` event.
    pub fn latest(events: &[Event]) -> Option<Self> {
        let e = events.iter().rfind(|e| e.data.kind == "context.summary")?;
        let b = body(e);
        Some(Self {
            keep_from: b.get("keep_from_seq")?.as_u64()?,
            text: text(&b, "text"),
            recent: b
                .get("recent_user")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default(),
            state: b.get("state").and_then(Value::as_str).map(str::to_owned),
        })
    }

    /// The message that stands in for the summarised part.
    pub fn message(&self, search: bool) -> Message {
        let mut t = format!("【較早的對話已整理成摘要】\n{}", self.text);
        if search {
            t.push('\n');
            t.push_str(crate::summary_words::SUMMARY_SEARCH);
        }
        if !self.recent.is_empty() {
            t.push_str("\n\n");
            t.push_str(crate::summary_words::SUMMARY_RECENT);
            t.push('\n');
            t.push_str(&self.recent.join("\n"));
        }
        if let Some(state) = &self.state {
            t.push_str("\n\n【整理時的現況】\n");
            t.push_str(state);
        }
        Message::text(Role::User, t)
    }
}

/// The tools each message's turn had called, for the messages a summary makes that worth saying (#496).
///
/// A note is settled once and never changes: later events add messages, they do not
/// rewrite earlier ones, or the whole conversation after them would miss the prompt cache.
/// So the turn the summary was written in says what it had called by then, and every
/// message after the summary says nothing was called before it; what came later is there to read.
/// The tools of an answer in `replaced` do not count: it is no longer part of the conversation.
pub(super) fn turn_notes(
    events: &[Event],
    replaced: &[(Option<i64>, i64)],
) -> HashMap<u64, Vec<String>> {
    let Some(at) = events
        .iter()
        .rposition(|e| e.data.kind == "context.summary")
    else {
        return HashMap::new();
    };
    let asks = |e: &&Event| {
        e.data.kind == "chat.user" && body(e).get("interjected") != Some(&Value::Bool(true))
    };
    let (before, after) = events.split_at(at);
    let mut notes: HashMap<u64, Vec<String>> = after
        .iter()
        .filter(asks)
        .map(|e| (e.seq, Vec::new()))
        .collect();
    if let Some(i) = before.iter().rposition(|e| asks(&e)) {
        notes.insert(before[i].seq, called_in(&before[i..], replaced));
    }
    notes
}

/// The names of the tools called in `events`, each once, but not by an answer in `replaced`.
fn called_in(events: &[Event], replaced: &[(Option<i64>, i64)]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for e in events.iter().filter(|e| e.data.kind == "step.model") {
        let turn = e.data.turn_id.map(|t| (e.data.thread_id, t));
        if turn.is_some_and(|t| replaced.contains(&t)) {
            continue;
        }
        let calls = body(e).get("calls").cloned().unwrap_or_default();
        for n in calls
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c.get("name")?.as_str())
        {
            if !names.iter().any(|x| x == n) {
                names.push(n.to_owned());
            }
        }
    }
    names
}

/// Seq before which tool results are collapsed (0: none).
pub(crate) fn collapse_before(events: &[Event]) -> u64 {
    events
        .iter()
        .filter(|e| e.data.kind == "context.collapsed")
        .filter_map(|e| body(e).get("before_seq")?.as_u64())
        .max()
        .unwrap_or(0)
}

/// Tool calls waiting for their results while events are replayed.
#[derive(Default)]
pub(super) struct Calls {
    open: Vec<String>,
    started: HashSet<String>,
    /// Calls started while the model was still writing them, whose step is not written (yet): `(id, name, args)`.
    partial: Vec<(String, String, Value)>,
}

impl Calls {
    /// Close the open calls with a note saying what is known: the model must
    /// be told a call that may have run (FR-loop-18).
    pub fn flush(&mut self, out: &mut Vec<Message>) {
        self.partial_calls(out);
        if self.open.is_empty() {
            return;
        }
        let parts = std::mem::take(&mut self.open)
            .into_iter()
            .map(|id| {
                let note = if self.started.contains(&id) {
                    "這一步可能已經執行過（程式中斷了），請先確認結果，再決定要不要再做一次。"
                } else {
                    "這一步沒有執行（程式中斷了）。"
                };
                Part::ToolResult {
                    id,
                    content: note.to_owned(),
                    is_error: true,
                }
            })
            .collect();
        super::push_parts(out, Role::User, parts);
    }

    /// A call started while it was written (`tool.call` with `partial`): its step comes after it when the turn went on;
    /// if the turn broke off first (a restart), the model reads it as the call it was, with the note that it may have run.
    pub fn called(&mut self, e: &Event) {
        let b = body(e);
        if b.get("partial").and_then(Value::as_bool) == Some(true) {
            let args = b.get("args").cloned().unwrap_or(Value::Null);
            self.partial.push((text(&b, "id"), text(&b, "name"), args));
        }
    }

    /// The partial calls that no step came to name, as calls of the model waiting for their notes.
    fn partial_calls(&mut self, out: &mut Vec<Message>) {
        let parts: Vec<Part> = std::mem::take(&mut self.partial)
            .into_iter()
            .map(|(id, name, args)| {
                self.open.push(id.clone());
                Part::ToolUse {
                    id,
                    name,
                    args_json: args.to_string(),
                }
            })
            .collect();
        if !parts.is_empty() {
            super::push_parts(out, Role::Assistant, parts);
        }
    }

    /// A step of the model that asked for tools.
    pub fn step(&mut self, e: &Event, model: Option<&str>, out: &mut Vec<Message>) {
        let b = body(e);
        // the calls this step names are the partial ones it comes after
        let named: Vec<String> = b
            .get("calls")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|c| text(c, "id"))
            .collect();
        self.partial.retain(|(id, ..)| !named.contains(id));
        self.flush(out);
        let mut parts = Vec::new();
        if let Some(t) = b.get("thinking")
            && model.is_some_and(|m| text(t, "model") == m)
            && !text(t, "signature").is_empty()
        {
            parts.push(Part::Thinking {
                text: text(t, "text"),
                signature: text(t, "signature"),
            });
        }
        let said = text(&b, "text");
        if !said.trim().is_empty() {
            parts.push(Part::Text(super::figures::shrink(&said, e.seq)));
        }
        for c in b
            .get("calls")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let id = text(c, "id");
            self.open.push(id.clone());
            parts.push(Part::ToolUse {
                id,
                name: text(c, "name"),
                args_json: c.get("args").map_or_else(|| "{}".into(), Value::to_string),
            });
        }
        super::push_parts(out, Role::Assistant, parts);
    }

    /// A tool began running.
    pub fn began(&mut self, e: &Event) {
        self.started.insert(text(&body(e), "id"));
    }

    /// A tool finished; its result is old enough to be collapsed if its seq
    /// is below `collapse`.
    pub fn finished(
        &mut self,
        e: &Event,
        collapse: u64,
        files: &super::Files,
        out: &mut Vec<Message>,
    ) {
        let b = body(e);
        let id = text(&b, "id");
        // not asked for by the model: what it found is told in a `loop.hint`
        if crate::project::made_by_engine(&id) {
            return;
        }
        self.open.retain(|o| *o != id);
        let mut content = text(&b, "text");
        // judged on the whole result, before it is collapsed
        let shown = content.clone();
        if e.seq < collapse && content.chars().count() > COLLAPSE_OVER {
            content = collapsed_note(e.seq);
        }
        let ok = matches!(b.get("outcome").and_then(Value::as_str), Some("done"));
        let mut parts = vec![Part::ToolResult {
            id,
            content,
            is_error: !ok,
        }];
        // a picture the tool took goes with it (the newest few; older ones are a line) (#555)
        parts.extend(
            b.get("detail")
                .and_then(|d| super::shots::part_for(e.seq, d, &shown, files)),
        );
        super::push_parts(out, Role::User, parts);
    }
}
