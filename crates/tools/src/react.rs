//! `react` (FR-chat-18): the Bot puts one of the emoji people can use on the
//! person's latest message. It writes the same `chat.reaction` event the chat
//! already shows, as a pill that is the Bot's (not the person's).

use serde_json::{Value, json};

use crate::{BoxFuture, Tool, ToolContext, ToolOutput};

/// The emoji of the person's picker (`web/src/features/chat/Reactions.tsx`).
pub const EMOJI: &[&str] = &[
    "❤️", "👍", "😂", "🎉", "🙏", "👀", "😊", "😍", "🥹", "😮", "😢", "😡", "🤔", "👏", "🙌", "💪",
    "🔥", "✨", "✅", "❌", "💯", "🚀", "☕", "🍰", "🌟", "💡", "📌", "👌", "🤝", "🫶",
];

pub(crate) struct React;

impl Tool for React {
    fn name(&self) -> &str {
        "react"
    }
    fn description(&self) -> &str {
        crate::words::REACT_DESC
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "emoji": { "type": "string" } },
            "required": ["emoji"],
        })
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        let args = crate::args::coerce(&self.schema(), args);
        Box::pin(async move {
            let args = match args {
                Ok(a) => a,
                Err(e) => return ToolOutput::error(e),
            };
            let emoji = args["emoji"].as_str().unwrap_or_default().trim();
            if !EMOJI.contains(&emoji) {
                return ToolOutput::error(crate::words::react_bad_emoji(&EMOJI.join(" ")));
            }
            let target = match ctx.db.last_user_seq(ctx.thread_id).await {
                Ok(Some(t)) => t,
                Ok(None) => return ToolOutput::error(crate::words::REACT_NO_MESSAGE),
                Err(e) => return ToolOutput::error(crate::words::react_failed(&e.to_string())),
            };
            let body = json!({ "target_seq": target, "emoji": emoji, "on": true });
            match ctx.emit("chat.reaction", &body).await {
                Ok(_) => ToolOutput::ok(crate::words::REACT_DONE),
                Err(e) => ToolOutput::error(crate::words::react_failed(&e.to_string())),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::setup;
    use anybot_store::NewEvent;

    async fn user_says(s: &crate::test_support::Setup, text: &str) -> u64 {
        let mut e = NewEvent::new("chat.user", "user", json!({ "text": text }).to_string());
        e.bot_id = Some(s.bot);
        e.thread_id = Some(s.thread);
        s.db.append(e).await.unwrap()
    }

    // FR-chat-18
    #[tokio::test]
    async fn the_bot_reacts_to_the_latest_message_of_the_person() {
        let s = setup("tools-react", 1).await;
        user_says(&s, "第一句").await;
        let last = user_says(&s, "第二句").await;
        let (ctx, _stop) = s.ctx("r1");
        let out = React.run(json!({ "emoji": "👍" }), ctx.clone()).await;
        assert!(!out.is_error, "{}", out.text);
        let got = s.bodies("chat.reaction").await;
        assert_eq!(got.len(), 1);
        assert_eq!(got[0]["target_seq"], last);
        assert_eq!(got[0]["emoji"], "👍");
        assert_eq!(got[0]["on"], true);
        let out = React.run(json!({ "emoji": "🦖" }), ctx.clone()).await;
        assert!(out.is_error && out.text.contains("👍"), "{}", out.text);
        let out = React.run(json!({}), ctx).await;
        assert!(out.is_error);
        assert_eq!(
            s.bodies("chat.reaction").await.len(),
            1,
            "nothing else written"
        );
    }

    #[tokio::test]
    async fn without_a_message_there_is_nothing_to_react_to() {
        let s = setup("tools-react-none", 1).await;
        let (ctx, _stop) = s.ctx("r2");
        let out = React.run(json!({ "emoji": "👍" }), ctx).await;
        assert!(out.is_error);
        assert!(s.bodies("chat.reaction").await.is_empty());
    }

    #[test]
    fn the_description_is_one_short_line_and_the_emoji_are_unique() {
        assert!(!React.description().contains('\n'));
        let mut e = EMOJI.to_vec();
        e.sort_unstable();
        e.dedup();
        assert_eq!(e.len(), EMOJI.len());
    }
}
