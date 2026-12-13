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

    /// The work notes may not lower an open goal: its goal and criteria stay word for word until the check
    /// passes it (INV-step-1). `None` when the call may run.
    pub(super) async fn notes_refusal(&self, name: &str, args: &Value) -> Result<Option<String>> {
        if name != "work_notes" {
            return Ok(None);
        }
        let before = self
            .agent
            .work_notes(self.thread.id)
            .await?
            .unwrap_or_default();
        let after = args["notes"].as_str().unwrap_or_default();
        let lowered = crate::goal::notes::lowered(&before, after);
        Ok((!lowered.is_empty()).then(|| goal_words::notes_lowered(&lowered)))
    }

    /// At the start of a turn: prepare `/plan`, `/goal`, plan approval, or plan abandonment.
    pub(super) async fn start_approved(&mut self) -> Result<()> {
        match self.mode {
            Mode::Approved => {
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
            Mode::Abandoned => {
                self.emit("work.notes", json!({ "text": "" })).await?;
                self.add_hint(goal_words::PLAN_ABANDONED.to_owned()).await
            }
            Mode::Goal => {
                let obj = crate::goal::mode::slash_arg(&self.replies.user, "goal").unwrap_or("");
                if obj.is_empty() {
                    return Ok(());
                }
                let notes = self
                    .agent
                    .work_notes(self.thread.id)
                    .await?
                    .unwrap_or_default();
                let has_open_goal = crate::goal::notes::goal(&notes).is_some_and(|g| !g.ticked);
                if !has_open_goal {
                    let seeded = goal_words::seed_goal(obj);
                    self.emit("work.notes", json!({ "text": seeded })).await?;
                }
                Ok(())
            }
            Mode::Plain | Mode::Plan | Mode::Check => Ok(()),
        }
    }
}
