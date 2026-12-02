//! The text sent to the agent for one turn.

use crate::types::{Message, Request, Role};

fn text_of(m: &Message) -> String {
    m.text_joined()
}

fn label(role: Role) -> &'static str {
    match role {
        Role::Assistant => crate::words::ASSISTANT,
        Role::User | Role::System => crate::words::USER,
    }
}

/// The prompt for `req`. The agent remembers earlier turns of its session,
/// so once `primed` only the new user message goes. The first prompt starts
/// with the Bot's instructions, then the earlier conversation if another
/// model held it so far, then the new message. `None` if there is nothing
/// new to say.
pub(super) fn text(req: &Request, primed: bool) -> Option<String> {
    let msgs = &req.messages;
    let split = msgs
        .iter()
        .rposition(|m| m.role != Role::User)
        .map_or(0, |i| i + 1);
    let (before, new) = msgs.split_at(split);
    let new: Vec<String> = new.iter().map(text_of).collect();
    let new = new.join("\n");
    if new.trim().is_empty() {
        return None;
    }
    if primed {
        return Some(new);
    }
    let mut out = String::new();
    let instructions: Vec<String> = before
        .iter()
        .filter(|m| m.role == Role::System)
        .map(text_of)
        .collect();
    if !instructions.is_empty() {
        out.push_str(&format!(
            "{}\n{}\n\n",
            crate::words::INSTRUCTIONS_HEAD,
            instructions.join("\n")
        ));
    }
    let history: Vec<String> = before
        .iter()
        .filter(|m| m.role != Role::System)
        .map(|m| {
            let t = text_of(m);
            // a group chat already says who spoke (【使用者】, 【name】)
            if t.starts_with('【') {
                t
            } else {
                format!("{}：{t}", label(m.role))
            }
        })
        .collect();
    if !history.is_empty() {
        out.push_str(&format!(
            "{}\n{}\n\n",
            crate::words::HISTORY_HEAD,
            history.join("\n")
        ));
    }
    out.push_str(&new);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::text;
    use crate::types::{Message, Part, Request, Role};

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
}
