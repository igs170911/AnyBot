//! How long the conversation is, which part of it to summarise, and the
//! summary itself (FR-loop-11～15).

use anybot_provider::{Message, Part, ProviderError, Request, Role, Thinking, Usage};
use anybot_store::{BotModel, Event};
use serde_json::Value;
use tokio::task::JoinSet;

use crate::meter::{Meter, add};

/// Longest piece sent to the summary model in one request, in characters.
const CHUNK_CHARS: usize = 40_000;
/// How many of the user's own latest sayings are kept as written.
pub(crate) const RECENT_SAYINGS: usize = 12;
/// What a picture costs, in tokens.
const IMAGE_TOKENS: f64 = 800.0;

/// Tokens of a text, roughly: a character of ASCII is a quarter token, any
/// other character about one.
pub(super) fn text_tokens(s: &str) -> f64 {
    let (ascii, other) = s.chars().fold((0u32, 0u32), |(a, o), c| {
        if c.is_ascii() { (a + 1, o) } else { (a, o + 1) }
    });
    f64::from(ascii) / 4.0 + f64::from(other)
}

pub(super) fn part_tokens(p: &Part) -> f64 {
    match p {
        Part::Text(t) => text_tokens(t),
        Part::Image { .. } => IMAGE_TOKENS,
        Part::ToolUse {
            name, args_json, ..
        } => 8.0 + text_tokens(name) + text_tokens(args_json),
        Part::ToolResult { content, .. } => 4.0 + text_tokens(content),
        Part::Thinking { text, .. } => text_tokens(text),
        _ => 0.0,
    }
}

/// `tokens` as a percent of `window`, rounded down.
pub(crate) fn percent(tokens: u64, window: u64) -> u32 {
    u32::try_from(tokens.saturating_mul(100) / window.max(1)).unwrap_or(u32::MAX)
}

fn is_unit(e: &Event) -> bool {
    matches!(
        e.data.kind.as_str(),
        "chat.user" | "text.done" | "step.model"
    )
}

/// The seq where the last `keep` messages begin: everything before it may be
/// summarised or collapsed. `None` when there are not more than `keep`.
pub(crate) fn boundary_seq(events: &[Event], keep: usize) -> Option<u64> {
    let from = events
        .iter()
        .rfind(|e| e.data.kind == "context.summary")
        .and_then(|e| {
            serde_json::from_str::<Value>(&e.data.body)
                .ok()?
                .get("keep_from_seq")?
                .as_u64()
        })
        .unwrap_or(0);
    let units: Vec<&Event> = events
        .iter()
        .filter(|e| is_unit(e) && e.seq >= from)
        .collect();
    // nothing before the first unit: with no more than `keep` there is nothing to cover
    let at = units.len().checked_sub(keep).filter(|at| *at > 0)?;
    units.get(at).map(|e| e.seq).filter(|s| *s > from)
}

/// How many of the last messages stay when so few fill the conversation that the usual number leaves nothing to cover.
const KEEP_WHEN_FULL: usize = 2;

/// [`boundary_seq`], and when that leaves nothing to cover in a conversation that is
/// `full`, with fewer messages kept: a few very long ones fill it too.
pub(crate) fn boundary_when(events: &[Event], keep: usize, full: bool) -> Option<u64> {
    let fewer = if full { KEEP_WHEN_FULL.min(keep) } else { 0 };
    boundary_seq(events, keep).or_else(|| (1..=fewer).rev().find_map(|k| boundary_seq(events, k)))
}

/// The user's last `n` messages before `seq`, oldest first, each led by the
/// time it was said (in `zone`), so a Bot reading it later can tell it is old.
pub(crate) fn recent_user(
    events: &[Event],
    seq: u64,
    n: usize,
    zone: &anybot_core::Zone,
) -> Vec<String> {
    let mut out: Vec<String> = events
        .iter()
        .filter(|e| e.data.kind == "chat.user" && e.seq < seq)
        .filter_map(|e| {
            let v = serde_json::from_str::<Value>(&e.data.body).ok()?;
            let text = v.get("text")?.as_str()?;
            let at = zone.minute(e.at_ms);
            (!text.trim().is_empty()).then(|| format!("[{at} {}] {text}", zone.name()))
        })
        .collect();
    let drop = out.len().saturating_sub(n);
    out.drain(..drop);
    out
}

/// The messages as plain text for the summary model (the system message left out).
pub(crate) fn render(messages: &[Message]) -> String {
    let mut out = String::new();
    for m in messages.iter().filter(|m| m.role != Role::System) {
        let who = match m.role {
            Role::Assistant => "Bot",
            _ => crate::summary_words::SUMMARY_USER,
        };
        out.push_str(&format!("【{who}】{}\n\n", m.text_joined()));
    }
    out
}

/// How a summary is written: its fixed format, and how long it may be in tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Style {
    system: &'static str,
    tokens: u32,
}

impl Style {
    const TALK: Self = Self {
        system: crate::summary_words::SUMMARY_SYSTEM,
        tokens: 1_500,
    };
    /// Work on a project goes on from more: what was read and learnt, each file changed, what was run.
    const CODE: Self = Self {
        system: crate::code_words::SUMMARY_SYSTEM,
        tokens: 4_000,
    };

    /// The style for a conversation (`code`: it works in a project) with a model that reads `window`
    /// tokens: a long summary would fill a small one again.
    pub(crate) fn of(code: bool, window: u64) -> Self {
        if code && window >= u64::from(Self::CODE.tokens) * 8 {
            Self::CODE
        } else {
            Self::TALK
        }
    }
}

/// Who writes a summary, and how.
#[derive(Debug, Clone, Copy)]
struct Writer<'a> {
    provider_id: i64,
    model: &'a str,
    style: Style,
}

/// A summary shorter than this has left things out, when what it covers is
/// longer than [`LONG_SOURCE_CHARS`] (#293).
const MIN_SUMMARY_CHARS: usize = 500;
const LONG_SOURCE_CHARS: usize = 2_000;
/// Said of a summary without a word in it.
const EMPTY: &str = "the summary came back empty twice";

/// The request for a summary of `body`; `short` is an earlier answer that
/// was too short, to be written again.
fn summary_request(by: Writer<'_>, body: &str, short: Option<&str>) -> Request {
    let mut messages = vec![
        Message::text(Role::System, by.style.system),
        Message::text(Role::User, body),
    ];
    if let Some(s) = short {
        messages.push(Message::text(Role::Assistant, s));
        let again = crate::summary_words::summary_too_short(s.chars().count());
        messages.push(Message::text(Role::User, again));
    }
    Request {
        model: by.model.to_owned(),
        messages,
        tools: Vec::new(),
        thinking: Thinking::Fast,
        max_tokens: Some(by.style.tokens),
        session: None,
        host: None,
        cwd: None,
        command: None,
    }
}

/// Cut `text` into pieces of at most [`CHUNK_CHARS`] characters, preferring line
/// ends and safely splitting overlong single lines at character boundaries (T-6).
fn chunks(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut current_chars = 0usize;
    for line in text.split_inclusive('\n') {
        let line_chars = line.chars().count();
        if line_chars > CHUNK_CHARS {
            if current_chars > 0 {
                out.push(String::new());
                current_chars = 0;
            }
            let mut slice = String::new();
            let mut count = 0usize;
            for ch in line.chars() {
                slice.push(ch);
                count += 1;
                if count == CHUNK_CHARS {
                    out.push(std::mem::take(&mut slice));
                    count = 0;
                }
            }
            if !slice.is_empty() {
                out.push(slice);
            }
            out.push(String::new());
            continue;
        }
        if current_chars > 0 && current_chars + line_chars > CHUNK_CHARS {
            out.push(String::new());
            current_chars = 0;
        }
        if let Some(c) = out.last_mut() {
            c.push_str(line);
            current_chars += line_chars;
        }
    }
    out.retain(|c| !c.trim().is_empty());
    out
}

/// Why there is no summary, and the longest one that was too short to stand for the conversation.
#[derive(Debug)]
pub(crate) struct Unwritten {
    pub error: ProviderError,
    pub short: Option<String>,
}

impl Unwritten {
    /// The model answered, both times with nothing.
    pub fn empty(&self) -> bool {
        self.short.is_none() && self.error.message == EMPTY
    }
}

impl From<ProviderError> for Unwritten {
    fn from(error: ProviderError) -> Self {
        Self { error, short: None }
    }
}

/// Write the summary of `text` with the first of `models` that can (the one in use, then the Bot's
/// others); the second is what all the calls that ended used, also when there is no summary (T-3, T-6).
pub(crate) async fn summarize(
    meter: &Meter,
    models: &[BotModel],
    style: Style,
    text: &str,
) -> (Result<String, Unwritten>, Usage) {
    let mut total = Usage::default();
    let mut failed: Option<Unwritten> = None;
    for m in models {
        let by = Writer {
            provider_id: m.provider_id,
            model: &m.model,
            style,
        };
        let e = match summary_of(meter, by, text, &mut total).await {
            Ok(t) => return (Ok(t), total),
            Err(e) => e,
        };
        // the reason told is the one of the model in use
        failed = Some(match failed {
            None => e,
            Some(first) => Unwritten {
                short: longer(first.short, e.short),
                ..first
            },
        });
    }
    let failed = failed.unwrap_or_else(|| other("no model to write the summary".into()).into());
    (Err(failed), total)
}

fn longer(a: Option<String>, b: Option<String>) -> Option<String> {
    [a, b]
        .into_iter()
        .flatten()
        .max_by_key(|t| t.chars().count())
}

async fn summary_of(
    meter: &Meter,
    by: Writer<'_>,
    text: &str,
    total: &mut Usage,
) -> Result<String, Unwritten> {
    let pieces = chunks(text);
    let long = text.chars().count() > LONG_SOURCE_CHARS;
    if pieces.len() <= 1 {
        return ask_summary(meter, by, text, long, total).await;
    }
    let mut set = JoinSet::new();
    for (i, piece) in pieces.into_iter().enumerate() {
        let (meter, req) = (meter.clone(), summary_request(by, &piece, None));
        set.spawn(async move { (i, meter.ask(by.provider_id, req, None).await) });
    }
    let mut parts: Vec<(usize, String)> = Vec::new();
    // every part is read to its end, also after one failed: it is paid for, and says what it used only there
    let mut failed = None;
    while let Some(done) = set.join_next().await {
        let part = done.map(|(i, got)| {
            add(total, got.used);
            got.words().map(|t| (i, t))
        });
        match part {
            Ok(Ok(p)) => parts.push(p),
            Ok(Err(e)) => failed = failed.or(Some(e)),
            Err(e) => failed = failed.or(Some(other(format!("summary chunk task failed: {e}")))),
        }
    }
    if let Some(e) = failed {
        return Err(e.into());
    }
    parts.sort_by_key(|(i, _)| *i);
    let merged: Vec<String> = parts.into_iter().map(|(_, t)| t).collect();
    ask_summary(meter, by, &merged.join("\n\n"), long, total).await
}

fn other(message: String) -> ProviderError {
    ProviderError {
        kind: anybot_provider::ErrorKind::Other,
        message,
    }
}

/// Ask for the summary of `body`; one that is too short is asked for once
/// more, and is a failure if it is still too short.
async fn ask_summary(
    meter: &Meter,
    by: Writer<'_>,
    body: &str,
    long: bool,
    total: &mut Usage,
) -> Result<String, Unwritten> {
    let enough =
        |t: &str| !t.trim().is_empty() && (!long || t.chars().count() >= MIN_SUMMARY_CHARS);
    let got = meter
        .ask(by.provider_id, summary_request(by, body, None), None)
        .await;
    add(total, got.used);
    let first = got.words()?;
    if enough(&first) {
        return Ok(first);
    }
    let req = summary_request(by, body, Some(&first));
    let got = meter.ask(by.provider_id, req, None).await;
    add(total, got.used);
    let (again, error) = match got.words() {
        Ok(t) if enough(&t) => return Ok(t),
        Ok(t) if t.trim().is_empty() && first.trim().is_empty() => (t, other(EMPTY.into())),
        Ok(t) => (t, other("the summary came back too short twice".into())),
        Err(e) => (String::new(), e),
    };
    let short = longer(Some(first), Some(again)).filter(|t| !t.trim().is_empty());
    Err(Unwritten { error, short })
}

/// The messages as JSON for the activity log: pictures are named, not copied.
pub(crate) fn prompt_json(messages: &[Message]) -> Value {
    let part = |p: &Part| match p {
        Part::Text(t) => serde_json::json!({ "type": "text", "text": t }),
        Part::Image { name, mime, data } => {
            serde_json::json!({ "type": "image", "name": name, "mime": mime, "bytes": data.len() })
        }
        Part::ToolUse {
            id,
            name,
            args_json,
        } => {
            serde_json::json!({ "type": "tool_use", "id": id, "name": name, "args": args_json })
        }
        Part::ToolResult {
            id,
            content,
            is_error,
        } => {
            serde_json::json!({ "type": "tool_result", "id": id, "text": content, "error": is_error })
        }
        Part::Thinking { text, .. } => serde_json::json!({ "type": "thinking", "text": text }),
        _ => Value::Null,
    };
    let list: Vec<Value> = messages
        .iter()
        .map(|m| serde_json::json!({ "role": m.role, "parts": m.content.iter().map(part).collect::<Vec<_>>() }))
        .collect();
    Value::Array(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_boundary_keeps_the_last_messages_and_waits_for_enough_of_them() {
        use crate::test_support::ev;
        let stored = |seq: u64, kind: &str| Event {
            seq,
            at_ms: 0,
            data: ev(1, Some(1), kind, &serde_json::json!({ "text": "字" })),
        };
        let events: Vec<Event> = (1..=8u64)
            .map(|s| stored(s, if s % 2 == 1 { "chat.user" } else { "text.done" }))
            .collect();
        assert_eq!(boundary_seq(&events, 6), Some(3));
        assert_eq!(boundary_seq(&events, 8), None);
        assert_eq!(boundary_seq(&events[..4], 6), None);
        // a few that fill the conversation on their own: fewer stay, the newest always does
        assert_eq!(boundary_when(&events[..4], 6, false), None);
        assert_eq!(boundary_when(&events[..4], 6, true), Some(3));
        assert_eq!(boundary_when(&events[..1], 6, true), None);
        let said = recent_user(&events, 5, 12, &anybot_core::Zone::UTC);
        assert_eq!(said.len(), 2);
        assert!(said[0].starts_with("[1970-01-01 00:00 UTC] "), "{said:?}");
    }

    #[test]
    fn the_percent_rounds_down_and_never_divides_by_zero() {
        assert_eq!(percent(64_000, 128_000), 50);
        assert_eq!(percent(1, 0), 100);
    }

    // INV-ctx-1
    #[test]
    fn chunks_splits_overlong_single_line_safely() {
        let long = "字".repeat(CHUNK_CHARS * 2 + 17);
        let parts = chunks(&long);
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().all(|p| p.chars().count() <= CHUNK_CHARS));
        assert_eq!(parts.concat(), long);
    }
}
