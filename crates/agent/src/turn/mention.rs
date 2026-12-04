//! A message that @-names a Bot the chat's Bot may ask: that Bot is asked
//! first by the engine, not left to the model (#449 9.2).

use super::{Call, Turn};
use crate::error::Result;

impl Turn<'_> {
    /// The `ask_bot` calls the turn's first step makes: one for each Bot the
    /// last message names. None in a group chat, when the message came from
    /// another Bot, or when this Bot has no `ask_bot`.
    pub(super) async fn mentions(&self) -> Result<Vec<Call>> {
        if self.speaker.is_some() || !self.tools.iter().any(|t| t.name() == "ask_bot") {
            return Ok(Vec::new());
        }
        let found = self.agent.mention_asks(self.thread.id, self.who).await?;
        Ok(found
            .into_iter()
            .enumerate()
            .map(|(i, args)| Call {
                id: format!("mention-{}-{i}", self.id),
                name: "ask_bot".to_owned(),
                args_json: args.to_string(),
            })
            .collect())
    }
}
