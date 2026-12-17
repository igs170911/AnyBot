//! When AnyBot itself blocks a step an external agent asked about (a rule,
//! AnyBot's own data, a plan being written), nobody asked the person, but
//! the agent only hears "refused" and may say the person did. Say here, in
//! the chat, whose doing it was.

use anybot_provider::PermissionAsk;
use anybot_store::NewEvent;
use serde_json::{Value, json};

use super::super::Turn;
use crate::error::Result;

/// Most characters of what was blocked that the notice shows.
const WHAT_CHARS: usize = 80;

/// What the agent wanted to do, for the notice: its title, else the path or
/// command it gave.
fn what_of(ask: &PermissionAsk) -> String {
    let given = ["path", "command"]
        .iter()
        .find_map(|k| ask.args.get(k).and_then(Value::as_str))
        .unwrap_or_default();
    let said = if ask.title.trim().is_empty() {
        given
    } else {
        ask.title.as_str()
    };
    said.trim().chars().take(WHAT_CHARS).collect()
}

/// The code of the reason the web shows, for the gate's own code of it.
fn reason_code(why: &str) -> &'static str {
    match why {
        "own_data" => "agent_block_own_data",
        "plan" => "agent_block_plan",
        _ => "agent_block_rule",
    }
}

impl Turn<'_> {
    /// Tell the person AnyBot blocked `ask` for `why` (`own_data`, `rule`,
    /// `plan`): once for each reason in a turn.
    pub(super) async fn tell_blocked(&mut self, ask: &PermissionAsk, why: &str) -> Result<()> {
        let code = reason_code(why);
        if self.replies.blocks_told.iter().any(|c| c == code) {
            return Ok(());
        }
        self.replies.blocks_told.push(code.to_owned());
        let text = anybot_core::coded(
            "agent_step_blocked",
            &[
                ("what", what_of(ask).as_str()),
                ("why", anybot_core::coded(code, &[]).as_str()),
            ],
        );
        let mut e = NewEvent::new("chat.notice", "bot", json!({ "text": text }).to_string());
        e.bot_id = Some(self.thread.bot_id);
        e.thread_id = Some(self.thread.id);
        self.agent.db().append(e).await?;
        Ok(())
    }
}
