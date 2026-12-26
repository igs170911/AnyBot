//! The content blocks sent to the agent for one turn.

use serde_json::{Value, json};

use super::AgentCommand;
use super::commands::{as_words, command};
use crate::types::{Message, Part, Request, Role};

/// Most pictures of the earlier conversation shown to an agent that was not there.
const EARLIER: usize = 4;

/// What the session the prompt goes to is like.
#[derive(Clone, Copy)]
pub(super) struct To<'a> {
    /// It remembers the conversation so far.
    pub primed: bool,
    /// It takes pictures.
    pub images: bool,
    /// The `/` commands it offers.
    pub commands: &'a [AgentCommand],
}

/// The blocks of one prompt, in the order the agent reads them.
#[derive(Default)]
struct Blocks {
    out: Vec<Value>,
    text: String,
    images: bool,
}

impl Blocks {
    fn say(&mut self, t: &str) {
        if t.is_empty() {
            return;
        }
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push('\n');
        }
        self.text.push_str(t);
    }

    fn show(&mut self, mime: &str, data: &[u8]) {
        self.end_text();
        self.out.push(json!({
            "type": "image",
            "mimeType": mime,
            "data": crate::base64::encode(data),
        }));
    }

    fn end_text(&mut self) {
        let mut text = std::mem::take(&mut self.text);
        if self.out.is_empty() {
            text = as_words(text);
        }
        if !text.trim().is_empty() {
            self.out.push(json!({ "type": "text", "text": text }));
        }
    }

    /// One part of a message: a picture goes as one when the agent takes pictures.
    fn part(&mut self, p: &Part) {
        match p {
            Part::Image { mime, data, .. } if self.images => self.show(mime, data),
            p => self.say(&text_of(p)),
        }
    }
}

fn text_of(p: &Part) -> String {
    let alone = Message {
        role: Role::User,
        content: vec![p.clone()],
    };
    alone.text_joined()
}

fn label(role: Role) -> &'static str {
    match role {
        Role::Assistant => crate::words::ASSISTANT,
        Role::User | Role::System => crate::words::USER,
    }
}

/// The prompt for `req`. The agent remembers earlier turns of its session,
/// so once `to.primed` only the new user message goes. The first prompt starts
/// with the Bot's instructions, then the earlier conversation if another
/// model held it so far, then the new message. `None` if there is nothing
/// new to say.
pub(super) fn blocks(req: &Request, to: To<'_>) -> Option<Vec<Value>> {
    let msgs = &req.messages;
    let split = msgs
        .iter()
        .rposition(|m| m.role != Role::User)
        .map_or(0, |i| i + 1);
    let (before, new) = msgs.split_at(split);
    let new: Vec<&Part> = new.iter().flat_map(|m| &m.content).collect();
    let is_empty = |p: &&Part| !matches!(p, Part::Image { .. }) && text_of(p).trim().is_empty();
    if new.iter().all(is_empty) {
        return None;
    }
    let mut out = Blocks {
        images: to.images,
        ..Blocks::default()
    };
    if !to.primed {
        first(&mut out, before);
    }
    new.into_iter().for_each(|p| out.part(p));
    out.end_text();
    Some(out.out)
}

/// The prompt that runs one of the agent's own `/` commands, when that is what `req` is: the pictures, then the
/// command as the only text (agents look for it in the first or the last text). What the agent was not told yet
/// waits for the next prompt.
pub(super) fn command_blocks(req: &Request, to: To<'_>) -> Option<Vec<Value>> {
    let text = command(req.command.as_deref()?, to.commands)?;
    let mut out = Blocks::default();
    let new = req
        .messages
        .iter()
        .rev()
        .take_while(|m| m.role == Role::User);
    let new: Vec<&Message> = new.collect();
    for p in new.iter().rev().flat_map(|m| &m.content) {
        if let Part::Image { mime, data, .. } = p
            && to.images
        {
            out.show(mime, data);
        }
    }
    out.out.push(json!({ "type": "text", "text": text }));
    Some(out.out)
}

/// The Bot's instructions and the conversation before the new message.
fn first(out: &mut Blocks, before: &[Message]) {
    let instructions: Vec<String> = before
        .iter()
        .filter(|m| m.role == Role::System)
        .map(Message::text_joined)
        .collect();
    if !instructions.is_empty() {
        out.text.push_str(&format!(
            "{}\n{}\n\n",
            crate::words::INSTRUCTIONS_HEAD,
            instructions.join("\n")
        ));
    }
    let said = before.iter().filter(|m| m.role != Role::System);
    let mut left = said
        .clone()
        .flat_map(|m| &m.content)
        .filter(|p| matches!(p, Part::Image { .. }))
        .count();
    let mut shown = Vec::new();
    let history: Vec<String> = said
        .map(|m| {
            let mut lines = Vec::new();
            for p in &m.content {
                if let Part::Image { name, mime, data } = p {
                    left -= 1;
                    if out.images && left < EARLIER {
                        shown.push((name, mime, data));
                        lines.push(crate::words::image_below(name));
                        continue;
                    }
                }
                lines.push(text_of(p));
            }
            lines.retain(|l| !l.is_empty());
            let t = lines.join("\n");
            // a group chat already says who spoke (【使用者】, 【name】)
            if t.starts_with('【') {
                t
            } else {
                format!("{}：{t}", label(m.role))
            }
        })
        .collect();
    if !history.is_empty() {
        out.text.push_str(&format!(
            "{}\n{}\n\n",
            crate::words::HISTORY_HEAD,
            history.join("\n")
        ));
    }
    for (name, mime, data) in shown {
        out.say(&crate::words::earlier_image(name));
        out.show(mime, data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to(primed: bool, images: bool) -> To<'static> {
        To {
            primed,
            images,
            commands: &[],
        }
    }

    /// The prompt of an agent that takes no pictures: one text.
    fn text(r: &Request, primed: bool) -> Option<String> {
        let all = blocks(r, to(primed, false))?;
        assert_eq!(all.len(), 1);
        Some(all[0]["text"].as_str().unwrap().to_owned())
    }

    /// What each block holds: its text, or the bytes of its picture.
    fn brief(all: &[Value]) -> Vec<&str> {
        let of = |v: &'_ Value| if v["type"] == "image" { "data" } else { "text" };
        all.iter().map(|v| v[of(v)].as_str().unwrap()).collect()
    }

    fn picture(name: &str, byte: u8) -> Part {
        Part::Image {
            name: name.into(),
            mime: "image/png".into(),
            data: vec![byte],
        }
    }

    fn req(msgs: Vec<Message>) -> Request {
        let mut r = Request::ask("default", "");
        r.messages = msgs;
        r
    }

    #[test]
    fn group_lines_keep_their_own_speaker_label() {
        let r = req(vec![
            Message::text(Role::System, "你是甲"),
            Message::text(Role::User, "【使用者】大家好\n【乙】我是乙"),
            Message::text(Role::Assistant, "我是甲"),
            Message::text(Role::User, "【使用者】@甲 講解一下"),
        ]);
        let t = text(&r, false).unwrap();
        assert!(t.contains("[先前的對話]\n【使用者】大家好\n【乙】我是乙\n助手：我是甲"));
        assert!(t.ends_with("【使用者】@甲 講解一下"));
        assert!(!t.contains("使用者：【"));
    }

    #[test]
    fn first_prompt_has_instructions_then_history_then_the_new_message() {
        let r = req(vec![
            Message::text(Role::System, "你是小幫手"),
            Message::text(Role::User, "嗨"),
            Message::text(Role::Assistant, "你好"),
            Message::text(Role::User, "今天呢"),
        ]);
        assert_eq!(
            text(&r, false).unwrap(),
            "[指示]\n你是小幫手\n\n[先前的對話]\n使用者：嗨\n助手：你好\n\n今天呢"
        );
        assert_eq!(text(&r, true).unwrap(), "今天呢");
    }

    #[test]
    fn a_new_conversation_sends_no_history_section() {
        let r = req(vec![Message::text(Role::User, "嗨")]);
        assert_eq!(text(&r, false).unwrap(), "嗨");
        assert_eq!(
            text(&req(vec![Message::text(Role::Assistant, "x")]), true),
            None
        );
    }

    #[test]
    fn acp_image_becomes_note() {
        let r = req(vec![Message {
            role: Role::User,
            content: vec![
                Part::Text("看這張".into()),
                Part::Image {
                    name: "a.png".into(),
                    mime: "image/png".into(),
                    data: vec![1],
                },
            ],
        }]);
        let t = text(&r, true).unwrap();
        assert!(t.contains("看這張"));
        assert!(t.contains("[圖片「a.png」沒有送給模型"));
    }

    #[test]
    fn a_picture_goes_where_it_stands_in_the_message() {
        let r = req(vec![Message {
            role: Role::User,
            content: vec![
                Part::Text("這兩張".into()),
                Part::Text("[a]".into()),
                picture("a.png", 0),
                Part::Text("[b]".into()),
                picture("b.png", 255),
            ],
        }]);
        let all = blocks(&r, to(true, true)).unwrap();
        assert_eq!(brief(&all), ["這兩張\n[a]", "AA==", "[b]", "/w=="]);
        assert_eq!(all[1]["mimeType"], "image/png");
    }

    #[test]
    fn an_agent_that_was_not_there_sees_the_last_pictures_of_the_conversation() {
        let old: Vec<Part> = (0..6).map(|n| picture(&format!("{n}.png"), n)).collect();
        let r = req(vec![
            Message {
                role: Role::User,
                content: old,
            },
            Message::text(Role::Assistant, "看到了"),
            Message::text(Role::User, "修好它"),
        ]);
        let all = blocks(&r, to(false, true)).unwrap();
        let brief = brief(&all);
        assert!(brief[0].contains("「1.png」沒有送") && brief[0].contains("「2.png」附在後面"));
        assert_eq!(brief[1], "Ag==");
        assert_eq!((brief.len(), *brief.last().unwrap()), (9, "修好它"));
    }

    // INV-acp-3
    #[test]
    fn a_command_goes_alone_and_what_is_none_goes_as_words() {
        let mut r = req(vec![
            Message::text(Role::System, "你是小幫手"),
            Message {
                role: Role::User,
                content: vec![
                    Part::Text("[今天]".into()),
                    Part::Text("/init 快".into()),
                    picture("a.png", 0),
                ],
            },
        ]);
        r.command = Some("/init 快".into());
        let offered = [AgentCommand {
            name: "init".into(),
            description: String::new(),
            hint: String::new(),
        }];
        let with = To {
            commands: &offered,
            ..to(false, true)
        };
        assert_eq!(
            brief(&command_blocks(&r, with).unwrap()),
            ["AA==", "/init 快"]
        );
        assert!(command_blocks(&r, to(true, true)).is_none());

        let r = req(vec![Message::text(Role::User, "/plugin install x")]);
        let said = text(&r, true).unwrap();
        assert!(!said.starts_with('/') && said.ends_with("/plugin install x"));
    }
}
