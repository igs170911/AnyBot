//! Planning (/plan) in the loop: while the plan is written only calls that look run, and the turn that
//! approves it turns the plan's goal into the goal the turn works to.

use anybot_provider::{Message, Part, Role};
use anybot_store::Event;
use serde_json::{Value, json};

#[cfg(test)]
mod agent_command_tests;
#[cfg(test)]
mod commands_tests;
#[cfg(test)]
mod review_tests;

use super::Turn;
use crate::error::Result;
use crate::goal::mode::{Mode, slash_arg};
use crate::goal::notes::{approve_plan, goal, has_plan, lowered, start_goal};
use crate::goal_words;

/// What the model is told instead of running `name(args)` in a turn of the kind `mode`.
pub(super) fn refused_in(mode: Mode, name: &str, args: &Value) -> Option<String> {
    match mode {
        Mode::Plan if !anybot_core::plan_allows(name, args) => Some(goal_words::plan_refused(name)),
        Mode::Look if !anybot_core::only_looks(name, args) => {
            Some(crate::code_words::look_refused(name))
        }
        Mode::Review
            if !anybot_core::only_looks(name, args)
                && !anybot_core::REVIEW_TOOLS.contains(&name) =>
        {
            Some(crate::code_words::review_refused(name))
        }
        _ => None,
    }
}

impl Turn<'_> {
    /// What the model is told instead of running `name(args)`, when a plan is being written (or a helper only
    /// finds something out) and the call does not only look; `None` when the call may run.
    pub(super) fn plan_refusal(&self, name: &str, args: &Value) -> Option<String> {
        refused_in(self.mode, name, args)
    }

    /// The person's message as a command for an external agent (`Request::command`), with the text files that came
    /// with it: when it starts with `/`, is no command or skill of AnyBot, and nothing answered it yet (INV-acp-3).
    pub(super) fn agent_command(&self, messages: &[Message]) -> Option<String> {
        let user = self.replies.user.as_str();
        if self.mode != Mode::Plain || self.speaker.is_some() || !user.trim_start().starts_with('/')
        {
            return None;
        }
        let new = messages.iter().rposition(|m| m.role != Role::User);
        let parts: Vec<&str> = messages[new.map_or(0, |i| i + 1)..]
            .iter()
            .flat_map(|m| &m.content)
            .filter_map(|p| match p {
                Part::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect();
        // a skill became its instruction, what another Bot asked says who asked: neither is the bare text
        let at = parts.iter().rposition(|t| *t == user)?;
        let files = parts[at + 1..].iter().filter(|t| crate::prompt::is_file(t));
        let all: Vec<&str> = std::iter::once(user).chain(files.copied()).collect();
        Some(all.join("\n\n"))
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
        let lowered = lowered(&before, after);
        Ok((!lowered.is_empty()).then(|| goal_words::notes_lowered(&lowered)))
    }

    /// At the start of a turn: what `/goal`, an approved or abandoned plan and a goal given up do to the notes,
    /// and what the model is told about it.
    pub(super) async fn start_approved(&mut self) -> Result<()> {
        let notes = self
            .agent
            .work_notes(self.thread.id)
            .await?
            .unwrap_or_default();
        match self.mode {
            Mode::Approved if notes.is_empty() => Ok(()),
            Mode::Approved => {
                let before = self.notes_before_plan().await?;
                let notes = match approve_plan(&notes, &before) {
                    Some(approved) => self.put_notes(approved).await?,
                    None => notes,
                };
                self.add_hint(goal_words::plan_approved(&notes)).await
            }
            Mode::Abandoned => {
                let before = self.notes_before_plan().await?;
                let open = goal(&before).filter(|g| !g.ticked);
                let kept = if open.is_some() {
                    before
                } else {
                    String::new()
                };
                self.put_notes(kept).await?;
                let said = open.map_or_else(
                    || goal_words::PLAN_ABANDONED.to_owned(),
                    |g| goal_words::plan_abandoned_goal_kept(&g.text),
                );
                self.add_hint(said).await
            }
            Mode::Dropped => {
                self.put_notes(String::new()).await?;
                self.add_hint(goal_words::GOAL_ABANDONED.to_owned()).await
            }
            Mode::Goal => {
                let objective = slash_arg(&self.replies.user, "goal").unwrap_or_default();
                if let Some(seeded) = start_goal(&notes, objective) {
                    self.put_notes(seeded).await?;
                }
                Ok(())
            }
            Mode::Review => {
                self.emit("review.started", json!({})).await?;
                let asked = self.asked_before().await?;
                self.add_hint(crate::code_words::review(&asked)).await
            }
            Mode::Plain | Mode::Plan | Mode::Look | Mode::Check => Ok(()),
        }
    }

    /// What the person asked for in this conversation before this turn: what the changes are to do.
    async fn asked_before(&self) -> Result<Vec<String>> {
        let events = self.agent.prompt_recent(self.thread).await?;
        let from = super::rebuild::began(&events);
        let most = crate::looping::RECENT_SAYINGS;
        Ok(crate::looping::recent_user(&events, from, most, &self.zone))
    }

    /// Write the notes for the person's command. The turn starts from them: a goal that passed earlier and is
    /// asked for again is a new one.
    async fn put_notes(&mut self, notes: String) -> Result<String> {
        self.emit("work.notes", json!({ "text": notes })).await?;
        self.goal.start = Some(notes.clone());
        Ok(notes)
    }

    /// The notes as they were before the plan was written into them; empty when there were none.
    async fn notes_before_plan(&self) -> Result<String> {
        let kind = anybot_tools::NOTES_EVENT;
        let all = self
            .agent
            .db()
            .thread_events_of_kind(self.thread.id, kind, 0, u64::MAX)
            .await?;
        // cleared notes are an answer too: a goal given up earlier does not come back
        let text = |e: &Event| {
            let body: Value = serde_json::from_str(&e.data.body).unwrap_or_default();
            body["text"].as_str().unwrap_or_default().trim().to_owned()
        };
        Ok(all
            .iter()
            .rev()
            .map(text)
            .find(|n| !has_plan(n))
            .unwrap_or_default())
    }
}
