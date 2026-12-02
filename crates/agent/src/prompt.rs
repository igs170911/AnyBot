//! Building the model's messages from a Bot's instructions and a thread's history.

#[cfg(test)]
mod tests;

use anybot_provider::{Message, Part, Role};
use anybot_store::Event;
use serde_json::Value;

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

fn speaker_of(e: &Event) -> Option<i64> {
    serde_json::from_str::<Value>(&e.data.body)
        .ok()?
        .get("speaker")?
        .as_i64()
}

/// What the chat screen can draw, so models use it instead of drawing with
/// characters (FR-chat-23～27). Added after every Bot's own instructions.
pub const RENDER_NOTE: &str = "【顯示方式】你的回答會在聊天畫面用 Markdown 排版：\
標題、清單、表格、程式碼框（標上語言）、$行內數學$ 和 $$區塊數學$$ 都會正常顯示。\
需要畫圖時，一律用 ```mermaid 程式碼框，畫面會畫成真正的圖：\
流程圖用 flowchart TD、時序圖用 sequenceDiagram、心智圖用 mindmap、\
甘特圖用 gantt、狀態圖用 stateDiagram-v2、類別圖用 classDiagram、圓餅圖用 pie。\
不要用 ASCII 字元或方框符號畫圖。";

fn push(out: &mut Vec<Message>, role: Role, text: String) {
    if let Some(last) = out.last_mut()
        && last.role == role
    {
        last.content.push(Part::Text(text));
        return;
    }
    out.push(Message {
        role,
        content: vec![Part::Text(text)],
    });
}

/// The system message from `instructions`, then each user message and each
/// turn's final text in order. Messages of the same role in a row (a turn
/// that failed before answering) are kept as parts of one message.
pub fn build_messages(instructions: &str, events: &[Event]) -> Vec<Message> {
    build(instructions, events, None)
}

/// Like [`build_messages`] for one member of a group chat: its own earlier
/// answers are assistant messages, the other members' are user messages that
/// start with `【name】`, and the user's own words start with `【使用者】`.
pub(crate) fn build_group_messages(
    instructions: &str,
    events: &[Event],
    view: &GroupView<'_>,
) -> Vec<Message> {
    build(instructions, events, Some(view))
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

fn build(instructions: &str, events: &[Event], group: Option<&GroupView<'_>>) -> Vec<Message> {
    let mut out = Vec::new();
    let system = if instructions.trim().is_empty() {
        RENDER_NOTE.to_owned()
    } else {
        format!("{instructions}\n\n{RENDER_NOTE}")
    };
    out.push(Message::text(Role::System, system));
    let replaced = replaced_turns(events);
    for e in events {
        match e.data.kind.as_str() {
            "chat.user" => {
                if let Some(t) = text_of(e) {
                    // in a group the user's words are labelled like the members'
                    let t = if group.is_some() {
                        format!("【使用者】{t}")
                    } else {
                        t
                    };
                    push(&mut out, Role::User, t);
                }
            }
            "text.done" => {
                if e.data
                    .turn_id
                    .is_some_and(|t| replaced.contains(&(e.data.thread_id, t)))
                {
                    continue;
                }
                let Some(t) = text_of(e) else { continue };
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
    out
}
