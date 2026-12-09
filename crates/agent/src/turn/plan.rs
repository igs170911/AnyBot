//! Planning (/plan) in the loop: while the plan is written only calls that look run, and the turn that
//! approves it turns the plan's goal into the goal the turn works to.

use serde_json::{Value, json};

use super::Turn;
use crate::error::Result;
use crate::goal::mode::Mode;
use crate::goal_words;

impl Turn<'_> {
    /// What the model is told instead of running `name(args)`, when a plan is being written and the call does
    /// not only look; `None` when the call may run.
    pub(super) fn plan_refusal(&self, name: &str, args: &Value) -> Option<String> {
        (self.mode == Mode::Plan && !anybot_core::plan_allows(name, args))
            .then(|| goal_words::plan_refused(name))
    }

    /// At the start of the turn that approves a plan: its 「計畫目標：」 becomes the goal, and the model is told
    /// to work through the notes to the end.
    pub(super) async fn start_approved(&mut self) -> Result<()> {
        if self.mode != Mode::Approved {
            return Ok(());
        }
        let Some(notes) = self.agent.work_notes(self.thread.id).await? else {
            return Ok(());
        };
        let notes = match crate::goal::notes::approve_plan(&notes) {
            Some(approved) => {
                self.emit("work.notes", json!({ "text": approved })).await?;
                approved
            }
            None => notes,
        };
        self.add_hint(goal_words::plan_approved(&notes)).await
    }
}
