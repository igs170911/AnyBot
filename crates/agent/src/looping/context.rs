//! How long the conversation is, which part of it to summarise, and the
//! summary itself (FR-loop-11～15).

use std::sync::Arc;

use anybot_provider::{Event as ModelEvent, Message, Part, ProviderError, Request, Role, Thinking};
use anybot_store::Event;
use serde_json::Value;
use tokio::task::JoinSet;

use crate::Gateway;

/// Longest piece sent to the summary model in one request, in characters.
const CHUNK_CHARS: usize = 40_000;
/// Longest summary asked for, in tokens.
const SUMMARY_TOKENS: u32 = 1_500;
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
            _ => crate::words::SUMMARY_USER,
        };
        out.push_str(&format!("【{who}】{}\n\n", m.text_joined()));
    }
    out
}

const SUMMARY_SYSTEM: &str = crate::words::SUMMARY_SYSTEM;

/// Collect the text and reported usage (if any) of one auxiliary model call (T-2).
pub(crate) async fn ask_text_with_usage(
    gateway: &Arc<dyn Gateway>,
    provider_id: i64,
    req: Request,
) -> Result<(String, Option<anybot_provider::Usage>), ProviderError> {
    let mut rx = gateway.chat(provider_id, req).await?;
    let mut text = String::new();
    let mut usage = None;
    while let Some(e) = rx.recv().await {
        match e {
            ModelEvent::TextDelta { text: t } => text.push_str(&t),
            ModelEvent::Usage {
                input,
                output,
                cache_read,
                cache_write,
            } => {
                usage = Some(anybot_provider::Usage {
                    input,
                    output,
                    cache_read,
                    cache_write,
                });
            }
            ModelEvent::Error { kind, message } => return Err(ProviderError { kind, message }),
            ModelEvent::Done { .. } => break,
            _ => {}
        }
    }
    Ok((text, usage))
}

/// Collect the text of one model call (no tools, no thinking).
pub(crate) async fn ask_text(
    gateway: &Arc<dyn Gateway>,
    provider_id: i64,
    req: Request,
) -> Result<String, ProviderError> {
    Ok(ask_text_with_usage(gateway, provider_id, req).await?.0)
}

/// A summary shorter than this has left things out, when what it covers is
/// longer than [`LONG_SOURCE_CHARS`] (#293).
const MIN_SUMMARY_CHARS: usize = 500;
const LONG_SOURCE_CHARS: usize = 2_000;

/// The request for a summary of `body`; `short` is an earlier answer that
/// was too short, to be written again.
fn summary_request(model: &str, body: &str, short: Option<&str>) -> Request {
    let mut messages = vec![
        Message::text(Role::System, SUMMARY_SYSTEM),
        Message::text(Role::User, body),
    ];
    if let Some(s) = short {
        messages.push(Message::text(Role::Assistant, s));
        let again = crate::words::summary_too_short(s.chars().count());
        messages.push(Message::text(Role::User, again));
    }
    Request {
        model: model.to_owned(),
        messages,
        tools: Vec::new(),
        thinking: Thinking::Fast,
        max_tokens: Some(SUMMARY_TOKENS),
        session: None,
        host: None,
        cwd: None,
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

fn add_usage(total: &mut anybot_provider::Usage, got: Option<anybot_provider::Usage>) {
    if let Some(u) = got {
        total.input = total.input.saturating_add(u.input);
        total.output = total.output.saturating_add(u.output);
        total.cache_read = total.cache_read.saturating_add(u.cache_read);
        total.cache_write = total.cache_write.saturating_add(u.cache_write);
    }
}

/// Write the summary of `text` and return the combined auxiliary usage (T-3, T-6).
pub(crate) async fn summarize_with_usage(
    gateway: Arc<dyn Gateway>,
    provider_id: i64,
    model: String,
    text: String,
) -> Result<(String, anybot_provider::Usage), ProviderError> {
    let pieces = chunks(&text);
    let long = text.chars().count() > LONG_SOURCE_CHARS;
    let mut total = anybot_provider::Usage::default();
    if pieces.len() <= 1 {
        let (summary, u) = ask_summary(&gateway, provider_id, &model, &text, long).await?;
        add_usage(&mut total, Some(u));
        return Ok((summary, total));
    }
    let mut set = JoinSet::new();
    for (i, piece) in pieces.into_iter().enumerate() {
        let (gw, model) = (gateway.clone(), model.clone());
        set.spawn(async move {
            let got =
                ask_text_with_usage(&gw, provider_id, summary_request(&model, &piece, None)).await;
            (i, got)
        });
    }
    let mut parts: Vec<(usize, String)> = Vec::new();
    while let Some(done) = set.join_next().await {
        let (i, got) = done.map_err(|e| ProviderError {
            kind: anybot_provider::ErrorKind::Other,
            message: format!("summary chunk task failed: {e}"),
        })?;
        let (part, u) = got?;
        add_usage(&mut total, u);
        parts.push((i, part));
    }
    parts.sort_by_key(|(i, _)| *i);
    let merged: Vec<String> = parts.into_iter().map(|(_, t)| t).collect();
    let (summary, u) =
        ask_summary(&gateway, provider_id, &model, &merged.join("\n\n"), long).await?;
    add_usage(&mut total, Some(u));
    Ok((summary, total))
}

/// Ask for the summary of `body`; one that is too short is asked for once
/// more, and is a failure if it is still too short.
async fn ask_summary(
    gateway: &Arc<dyn Gateway>,
    provider_id: i64,
    model: &str,
    body: &str,
    long: bool,
) -> Result<(String, anybot_provider::Usage), ProviderError> {
    let mut total = anybot_provider::Usage::default();
    let (first, u1) =
        ask_text_with_usage(gateway, provider_id, summary_request(model, body, None)).await?;
    add_usage(&mut total, u1);
    if !long || first.chars().count() >= MIN_SUMMARY_CHARS {
        return Ok((first, total));
    }
    let req = summary_request(model, body, Some(&first));
    let (again, u2) = ask_text_with_usage(gateway, provider_id, req).await?;
    add_usage(&mut total, u2);
    if again.chars().count() >= MIN_SUMMARY_CHARS {
        return Ok((again, total));
    }
    Err(ProviderError {
        kind: anybot_provider::ErrorKind::Other,
        message: "the summary came back too short twice".into(),
    })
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
