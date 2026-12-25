//! Building a turn's messages again from the event log.

use anybot_provider::Message;
use anybot_store::{Event, NewEvent};
use serde_json::json;

use super::{Base, Turn};
use crate::error::Result;
use crate::prompt::{Files, GroupView, Replay, build_group_messages, build_messages_with};

impl Turn<'_> {
    /// Build the messages again from the event log: the log is the truth, so
    /// this is how a summary, a collapse or another model takes effect.
    pub(super) async fn reload(&mut self) -> Result<()> {
        let agent = self.agent;
        let mut history = agent.prompt_recent(self.thread).await?;
        // The answer being replaced is not part of the conversation any more, its steps and tools neither: the first
        // time this turn's own start, which says so, is not in the log yet.
        if let Some(old) = self.regenerates {
            history.push(self.replacing(old, history.last().map_or(0, |e| e.seq) + 1));
        }
        let files = agent.load_files(&history).await?;
        self.messages = self.build_from(&history, &files);
        let model = self.model().cloned();
        self.est.recall(&history, model.as_ref());
        crate::prompt::add_viewed_note(&mut self.messages, &history);
        self.prompt_dirty = true;
        self.read_message_rules().await?;
        Ok(())
    }

    /// The start of this turn as the log will have it, for the turn it writes again.
    fn replacing(&self, old: i64, seq: u64) -> Event {
        let body = json!({ "regenerates": old }).to_string();
        let mut data = NewEvent::new("turn.started", "bot", body);
        data.thread_id = Some(self.thread.id);
        data.turn_id = Some(self.id);
        Event {
            seq,
            at_ms: 0,
            data,
        }
    }

    /// The messages of `history` as the model in use reads them.
    pub(super) fn build_from(&self, history: &[Event], files: &Files) -> Vec<Message> {
        let model = self.model().map(|m| m.model.clone());
        let voice = matches!(self.base, Base::Bot(_, true));
        let replay = Replay {
            model: model.as_deref(),
            dated: Some(self.zone),
            search: self.tools.iter().any(|t| t.name() == "activity_search"),
            skills: Some(&self.skills),
            memory: Some(&self.memory),
            bots: Some(&self.bots),
            closed: Some(&self.closed),
            project: Some(&self.project)
                .filter(|p| !p.is_empty())
                .map(String::as_str),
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
