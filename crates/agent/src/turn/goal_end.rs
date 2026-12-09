//! A turn whose model stopped talking: work left by its own account goes on (#561), a few times at most; a goal
//! set with /goal goes on until it is reached, with the next step named, and a model that hands the work back is
//! told to do it itself. Only a model that keeps stopping without doing anything is taken to the person.

use anybot_provider::{Message, Role};
use serde_json::json;

use super::Turn;
use super::go_on::{GOAL_IDLE, MAX_GO_ON, unfinished};
use super::machine::{End, Phase};
use super::pause::Pause;
use crate::error::Result;
use crate::goal::mode::Mode;
use crate::goal::notes::{Goal, Sheet, sheet};
use crate::goal_words;

impl Turn<'_> {
    /// Go on, or end the turn.
    pub(super) async fn go_on_or_end(&mut self) -> Result<Phase> {
        // a plan is the answer itself: it waits for the person, it does not go on
        if self.mode == Mode::Plan {
            return Ok(Phase::End(End::Done));
        }
        let notes = self.agent.work_notes(self.thread.id).await?;
        let sheet = notes.as_deref().map(sheet).unwrap_or_default();
        let said = match sheet.goal.clone().filter(|g| !g.ticked) {
            Some(g) => match self.goal_nudge(&g, &sheet) {
                Some(said) => said,
                None => {
                    self.record_step().await?;
                    return Ok(Phase::Paused(Pause::Stuck("stuck_goal_idle")));
                }
            },
            None if self.go_on < MAX_GO_ON => match unfinished(notes.as_deref(), &self.step_text) {
                Some(said) => said,
                None => return Ok(Phase::End(End::Done)),
            },
            None => return Ok(Phase::End(End::Done)),
        };
        self.say_go_on(said).await
    }

    /// Tell the model to go on, after the step it just ended.
    pub(super) async fn say_go_on(&mut self, said: String) -> Result<Phase> {
        self.go_on += 1;
        self.cut.0 = false;
        self.record_step().await?;
        self.emit("loop.hint", json!({ "text": said })).await?;
        self.messages.push(Message::text(Role::User, said));
        Ok(Phase::Prepare)
    }

    /// What sends the model on toward the open goal `g`: the hand-it-back warning when it handed the work back,
    /// otherwise the next step and how long it has gone; the last time before the person is asked, it is first
    /// told to think why and change the method. `None` when it kept stopping without doing anything.
    fn goal_nudge(&mut self, g: &Goal, sheet: &Sheet) -> Option<String> {
        let ran = self.replies.ran();
        let (at, idle) = self.goal_idle;
        let idle = if at == ran { idle + 1 } else { 1 };
        self.goal_idle = (ran, idle);
        if idle > GOAL_IDLE {
            self.goal_idle = (ran, 0);
            return None;
        }
        let said = if crate::goal::bail::bails(&self.step_text) {
            goal_words::go_on_bail(&g.text)
        } else {
            let took = crate::words::took(self.started.elapsed().as_secs());
            let next = sheet.open.first().map(String::as_str);
            goal_words::go_on_goal(&g.text, next, &[], &took, self.go_on + 1)
        };
        Some(if idle == GOAL_IDLE {
            format!("{}\n{said}", goal_words::CHANGE_METHOD)
        } else {
            said
        })
    }
}

#[cfg(test)]
#[path = "goal_end_tests.rs"]
mod tests;
