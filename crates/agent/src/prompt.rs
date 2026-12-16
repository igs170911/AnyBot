//! Building the model's messages from a Bot's instructions and a thread's history.

mod attach;
#[cfg(test)]
mod budget_tests;
#[cfg(test)]
mod bug_props_tests;
#[cfg(test)]
mod cache_tests;
#[cfg(test)]
mod render_eval_cases_tests;
#[cfg(test)]
mod render_eval_judge_tests;
#[cfg(test)]
mod render_eval_tests;
mod screens;
pub(crate) mod shots;
mod steps;
#[cfg(test)]
mod steps_tests;
#[cfg(test)]
mod tests;
mod viewed;

pub(crate) use attach::{Files, rejects_images, without_images};
pub(crate) use shots::{is_from_tool, needs_reading};
pub(crate) use steps::Replay;
pub(crate) use steps::collapse_before as collapsed_before;
pub(crate) use viewed::add_viewed_note;

use anybot_provider::{Message, Part, Role};
use anybot_store::Event;
use serde_json::Value;

use crate::projection::attachments_of;

/// Who is speaking in a group chat, and the names of everyone in it.
pub(crate) struct GroupView<'a> {
    /// The Bot the messages are built for.
    pub me: i64,
    /// Members as `(id, name)`.
    pub names: &'a [(i64, String)],
}

impl GroupView<'_> {
    fn name_of(&self, id: i64) -> &str {
        self.names
            .iter()
            .find(|(i, _)| *i == id)
            .map_or("?", |(_, n)| n.as_str())
    }
}

fn text_of(e: &Event) -> Option<String> {
    let v: Value = serde_json::from_str(&e.data.body).ok()?;
    let t = v.get("text")?.as_str()?;
    (!t.trim().is_empty()).then(|| t.to_owned())
}

/// AnyBot's own hint to the model, as a user message.
fn hint(calls: &mut steps::Calls, out: &mut Vec<Message>, e: &Event) {
    calls.flush(out);
    if let Some(t) = text_of(e) {
        push(out, Role::User, t);
    }
}

/// A message brought from the old version: the person's words or the Bot's reply (wiki 22).
fn push_imported(calls: &mut steps::Calls, out: &mut Vec<Message>, e: &Event) {
    calls.flush(out);
    let Some(t) = text_of(e) else { return };
    let user = serde_json::from_str::<Value>(&e.data.body)
        .ok()
        .is_some_and(|v| v.get("role").and_then(Value::as_str) == Some("user"));
    push(out, if user { Role::User } else { Role::Assistant }, t);
}

fn speaker_of(e: &Event) -> Option<i64> {
    serde_json::from_str::<Value>(&e.data.body)
        .ok()?
        .get("speaker")?
        .as_i64()
}

/// What the chat screen can draw, so models use it instead of drawing with
/// characters (FR-chat-23～27). Added after every Bot's own instructions.
pub const RENDER_NOTE: &str = "【顯示方式】解釋、比較、規劃、回報時,能用圖或卡一眼看懂就畫:比較→表格;趨勢/占比→```chart;流程/架構→```mermaid;心智圖→```markmap;步驟/進度/數字→```widget 標籤。不要用 ASCII。簡答、純文字要求不畫。只用真資料。\
自由 ```widget(禁連網,var(--ink/--sub/--card/--line/--acc/--ok/--bad),button.primary,anybot.send(\"字\"))標籤做不到才用。出處用表(來源|重點|日期|連結)。長報告用 page。\
僅限 ```widget:<ab-card title tone><ab-grid cols><ab-stat label value delta><ab-badge tone><ab-progress value max label><ab-steps><ab-checklist><li><ab-diff><ab-tabs><section title><ab-collapse title open><ab-filter all>(data-tag)<ab-table search sort export><ab-choice title send><ab-chart type=bar|line|pie|donut title export>\
<ab-form send> name/label/value:<ab-input><ab-textarea><ab-number><ab-date><ab-time><ab-color><ab-switch><ab-rating><ab-slider min max step unit><ab-stepper min max step> option:<ab-select><ab-radio><ab-multi><ab-quiz label>(correct feedback) <ab-carousel><section> <ab-timeline><li date> <ab-sparkline>[1,2,3]\
";

fn push(out: &mut Vec<Message>, role: Role, text: String) {
    push_parts(out, role, vec![Part::Text(text)]);
}

fn push_parts(out: &mut Vec<Message>, role: Role, parts: Vec<Part>) {
    if let Some(last) = out.last_mut()
        && last.role == role
    {
        last.content.extend(parts);
        return;
    }
    out.push(Message {
        role,
        content: parts,
    });
}

/// `/name rest` as the instruction to use that skill, when `name` is one of
/// the skills in `index` (the lines `name: description` of the prompt),
/// ignoring case (FR-skill-14, FR-chat-6). Anything else is not a command.
fn slash_skill(text: &str, index: Option<&str>) -> Option<String> {
    let rest = text.trim_start().strip_prefix('/')?;
    let (typed, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let name = index?
        .lines()
        .filter_map(|l| l.split_once(": ").map(|(n, _)| n))
        .find(|n| !typed.is_empty() && n.to_lowercase() == typed.to_lowercase())?;
    Some(crate::words::slash_instruction(name, args.trim()))
}

/// A user message: its words (if any), then what its files become.
fn user_parts(e: &Event, files: &Files, skills: Option<&str>) -> Vec<Part> {
    let body: Value = serde_json::from_str(&e.data.body).unwrap_or(Value::Null);
    // a message sent while the Bot worked says so (#292)
    let wrap = |t: String| match body.get("interjected").and_then(Value::as_bool) {
        Some(true) => crate::words::interjected(&t),
        _ => t,
    };
    // the question another Bot put to this one (`ask_bot`)
    let wrap = |t: String| match body["asked_by"]["name"].as_str() {
        Some(name) => crate::words::asked_by(name, &t),
        None => wrap(t),
    };
    // typed beside an open workflow canvas: 「這個」 is that one (FR-wf-22)
    let wrap = |t: String| match (
        body["canvas"]["id"].as_i64(),
        body["canvas"]["name"].as_str(),
    ) {
        (Some(id), Some(name)) => crate::words::beside_canvas(id, name, &t),
        _ => wrap(t),
    };
    let mut parts: Vec<Part> = text_of(e)
        .map(|t| slash_skill(&t, skills).unwrap_or(t))
        .map(wrap)
        .into_iter()
        .map(Part::Text)
        .collect();
    for a in attachments_of(&body) {
        parts.extend(attach::parts_for(&a, files));
    }
    parts
}

/// The system message from `instructions`, then each user message and each
/// turn's final text in order. Messages of the same role in a row (a turn
/// that failed before answering) are kept as parts of one message.
pub fn build_messages(instructions: &str, events: &[Event]) -> Vec<Message> {
    build(instructions, events, None, &Files::new(), Replay::default())
}

/// [`build_messages`] with the bytes of the files the messages came with.
pub(crate) fn build_messages_with(
    instructions: &str,
    events: &[Event],
    files: &Files,
    replay: Replay<'_>,
) -> Vec<Message> {
    build(instructions, events, None, files, replay)
}

/// Like [`build_messages`] for one member of a group chat: its own earlier
/// answers are assistant messages, the other members' are user messages that
/// start with `【name】`, and the user's own words start with `【使用者】`.
pub(crate) fn build_group_messages(
    instructions: &str,
    events: &[Event],
    view: &GroupView<'_>,
    files: &Files,
    replay: Replay<'_>,
) -> Vec<Message> {
    build(instructions, events, Some(view), files, replay)
}

/// Turns whose answer was replaced by a regenerated one.
fn replaced_turns(events: &[Event]) -> Vec<(Option<i64>, i64)> {
    events
        .iter()
        .filter(|e| e.data.kind == "turn.started")
        .filter_map(|e| {
            let v: Value = serde_json::from_str(&e.data.body).ok()?;
            Some((e.data.thread_id, v.get("regenerates")?.as_i64()?))
        })
        .collect()
}

/// The system message: the Bot's instructions, how to report work, what the
/// screen can draw, then the skills the Bot knows (③ of FR-loop-1). Nothing in it changes during a conversation.
fn system_text(instructions: &str, replay: &Replay<'_>) -> String {
    let mut parts = Vec::new();
    if !instructions.trim().is_empty() {
        parts.push(instructions);
    }
    parts.push(crate::words::WORK_RULES);
    parts.push(RENDER_NOTE);
    let skills = replay.skills.map(crate::words::skills_section);
    parts.extend(skills.as_deref());
    let memory = replay.memory.map(crate::words::memory_section);
    parts.extend(memory.as_deref());
    let bots = replay.bots.map(crate::words::bots_section);
    parts.extend(bots.as_deref());
    parts.join("\n\n")
}

fn build(
    instructions: &str,
    events: &[Event],
    group: Option<&GroupView<'_>>,
    files: &Files,
    replay: Replay<'_>,
) -> Vec<Message> {
    let system = system_text(instructions, &replay);
    let mut out = vec![Message::text(Role::System, system)];
    let replaced = replaced_turns(events);
    let summary = steps::Summary::latest(events);
    let collapse = steps::collapse_before(events);
    let carried = carried_memory(events);
    if let Some(s) = &summary {
        out.push(s.message(replay.search));
    }
    let mut calls = steps::Calls::default();
    let mut date = String::new();
    let mut screens = screens::Screens::default();
    let this_turn = summary.is_some().then(|| steps::this_turn_tools(events));
    for e in events {
        if summary.as_ref().is_some_and(|s| e.seq < s.keep_from) {
            continue;
        }
        let kind = e.data.kind.as_str();
        let redone = e
            .data
            .turn_id
            .is_some_and(|t| replaced.contains(&(e.data.thread_id, t)));
        if group.is_none() && !redone {
            match kind {
                "step.model" => calls.step(e, replay.model, &mut out),
                "tool.started" => calls.began(e),
                "tool.finished" => calls.finished(e, collapse, files, &mut out),
                "loop.hint" => hint(&mut calls, &mut out, e),
                _ => {}
            }
        }
        match kind {
            "mcp.app_context" => screens.note(e),
            "chat.user" => {
                calls.flush(&mut out);
                let mut parts = user_parts(e, files, replay.skills);
                if group.is_some() && !parts.is_empty() {
                    // in a group the user's words are labelled like the members'
                    match parts.first_mut() {
                        Some(Part::Text(s)) => s.insert_str(0, "【使用者】"),
                        _ => parts.insert(0, Part::Text("【使用者】".to_owned())),
                    }
                }
                parts.extend(screens.take());
                if let Some(found) = carried.get(&e.seq).filter(|t| !t.trim().is_empty()) {
                    parts.push(Part::Text(crate::words::memory_found(found)));
                }
                if let Some((seq, names)) = &this_turn
                    && *seq == e.seq
                {
                    parts.push(Part::Text(crate::words::turn_tools(names)));
                }
                if let Some(zone) = replay.dated
                    && let Some(note) = date_note(&zone, e, &mut date)
                {
                    parts.insert(0, Part::Text(note));
                }
                if !parts.is_empty() {
                    push_parts(&mut out, Role::User, parts);
                }
            }
            "chat.imported" => push_imported(&mut calls, &mut out, e),
            "text.done" => {
                calls.flush(&mut out);
                if redone {
                    continue;
                }
                let Some(t) = final_text_of(e) else { continue };
                match (group, speaker_of(e)) {
                    (Some(g), Some(who)) if who != g.me => {
                        push(&mut out, Role::User, format!("【{}】{t}", g.name_of(who)));
                    }
                    _ => push(&mut out, Role::Assistant, t),
                }
            }
            _ => {}
        }
    }
    calls.flush(&mut out);
    out
}

/// The memory found for each user message when it was sent, by the message's seq (FR-mem-19):
/// written once and never changed, so the prompt stays the same and can be cached.
fn carried_memory(events: &[Event]) -> std::collections::HashMap<u64, String> {
    events
        .iter()
        .filter(|e| e.data.kind == "memory.carried")
        .filter_map(|e| {
            let v: Value = serde_json::from_str(&e.data.body).ok()?;
            Some((v.get("seq")?.as_u64()?, v.get("text")?.as_str()?.to_owned()))
        })
        .collect()
}

/// Replace bulky ```widget HTML blocks in past assistant replies with a one-line
/// summary when replaying history to the model, keeping context compact while the
/// UI still renders the full interactive widget from stored events.
pub(crate) fn compact_widgets(text: &str) -> String {
    if !text.contains("```widget") {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("```widget") {
        out.push_str(&rest[..start]);
        let after = &rest[start + "```widget".len()..];
        let Some(nl) = after.find('\n') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let body_and_rest = &after[nl + 1..];
        let Some(end) = body_and_rest.find("\n```") else {
            out.push_str(&rest[start..]);
            return out;
        };
        let body = &body_and_rest[..end];
        let title = widget_title(body);
        match title {
            Some(t) => out.push_str(&format!("[interactive widget: {t}]")),
            None => out.push_str("[interactive widget shown]"),
        }
        rest = &body_and_rest[end + "\n```".len()..];
    }
    out.push_str(rest);
    out
}

fn widget_title(html: &str) -> Option<&str> {
    let idx = html.find("title=\"")?;
    let after = &html[idx + "title=\"".len()..];
    let end = after.find('"')?;
    let t = after[..end].trim();
    (!t.is_empty()).then_some(t)
}

/// The last step's words when the turn had steps (the earlier ones are in
/// their own events), else all of the turn's text.
fn final_text_of(e: &Event) -> Option<String> {
    let v: Value = serde_json::from_str(&e.data.body).ok()?;
    let t = v
        .get("final")
        .and_then(Value::as_str)
        .or_else(|| v.get("text")?.as_str())?;
    (!t.trim().is_empty()).then(|| compact_widgets(t))
}

/// The date line for a user message: with the first one, and when the day
/// (in `zone`) changed since the last one that had it.
fn date_note(zone: &anybot_core::Zone, e: &Event, last: &mut String) -> Option<String> {
    let day = zone.date(e.at_ms);
    if *last == day {
        return None;
    }
    *last = day;
    Some(crate::words::environment(last, zone.name()))
}
