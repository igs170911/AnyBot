//! Building a turn's messages again from the event log.

use anybot_provider::Message;

use super::{Base, Turn};
use crate::error::Result;
use crate::prompt::{Files, GroupView, Replay, build_group_messages, build_messages_with};

impl Turn<'_> {
    /// Build the messages again from the event log: the log is the truth, so
    /// this is how a summary, a collapse or another model takes effect.
    pub(super) async fn reload(&mut self) -> Result<()> {
        let agent = self.agent;
        let mut history = agent.prompt_recent(self.thread).await?;
        // The answer being replaced is not part of the conversation any more.
        let (old, thread_id) = (self.regenerates, self.thread.id);
        history.retain(|e| {
            let mine = e.data.turn_id == old && e.data.thread_id == Some(thread_id);
            !(mine && e.data.kind == "text.done")
        });
        let files = agent.load_files(&history).await?;
        self.messages = self.build_from(&history, &files);
        crate::prompt::add_viewed_note(&mut self.messages, &history);
        self.prompt_dirty = true;
        self.read_message_rules().await?;
        Ok(())
    }

    /// The messages of `history` as the model in use reads them.
    pub(super) fn build_from(
        &self,
        history: &[anybot_store::Event],
        files: &Files,
    ) -> Vec<Message> {
        let model = self.model().map(|m| m.model.clone());
        let voice = matches!(self.base, Base::Bot(_, true));
        let replay = Replay {
            model: model.as_deref(),
            dated: Some(self.zone),
            search: self.tools.iter().any(|t| t.name() == "activity_search"),
            skills: Some(&self.skills),
            memory: Some(&self.memory),
            bots: Some(&self.bots),
            voice,
        };
        match &self.base {
            Base::Group {
                instructions,
                me,
                names,
            } => {
                let view = GroupView { me: *me, names };
                build_group_messages(instructions, history, &view, files, replay)
            }
            Base::Bot(instructions, _) => build_messages_with(instructions, history, files, replay),
        }
    }
}
