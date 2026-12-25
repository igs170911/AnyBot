//! A turn whose model stopped talking: work left by its own account goes on (#561), a few times at most; a goal
//! set with /goal goes on until the independent check passes it, with the next step and the check's gaps named;
//! a model that hands the work back is told to do it itself; /check ends with the same check. Only a model that
//! keeps stopping without doing anything, a check that keeps failing, or one that needs the person stops it.

use anybot_provider::{Message, Role};
use serde_json::json;

use super::Turn;
use super::go_on::{GOAL_IDLE, MAX_GO_ON, unfinished};
use super::machine::{End, Phase};
use super::pause::Pause;
use super::verify::{Checked, Scope};
use crate::error::Result;
use crate::goal::mode::Mode;
use crate::goal::notes::{Goal, Sheet, set_goal, sheet};
use crate::goal::verdict::{Ask, Verdict};
use crate::goal_words;

/// How many times one turn runs the check before the person is asked.
pub(super) const MAX_CHECKS: u32 = anybot_core::limits::GOAL_MAX_CHECKS;
/// How many times a non-/goal turn that already used tools is pushed to pivot instead of bailing out.
pub(super) const MAX_BAIL_PIVOT: u32 = anybot_core::limits::GOAL_MAX_BAIL_PIVOTS;

/// What a turn keeps about its goal.
#[derive(Debug, Default)]
pub(super) struct GoalRun {
    /// The work notes when the turn started.
    pub start: Option<String>,
    /// The step count at the last time it was told to go on, and how many times in a row it stopped again
    /// without doing anything in between.
    pub idle: (usize, u32),
    /// Checks run so far (since the last pause).
    pub checks: u32,
    /// Checks that failed in a row.
    pub fails: u32,
    /// What the last failed check found missing.
    pub gaps: Vec<String>,
    /// The next nudge first tells it to think why it is stuck and change the method.
    pub change: bool,
    /// How many times a regular turn was nudged to pivot after trying to bail out.
    pub bail_pivots: u32,
}

impl GoalRun {
    /// The goal of a turn that starts with these work notes.
    pub(super) fn new(start: Option<String>) -> Self {
        Self {
            start,
            ..Self::default()
        }
    }
}

/// What a check is about: the goal of the notes, or the work a /check looks back at.
enum Target {
    Goal(Goal, Sheet, String),
    Check(String),
}

impl Turn<'_> {
    /// Go on, or end the turn.
    pub(super) async fn go_on_or_end(&mut self) -> Result<Phase> {
        // a plan is the answer itself: it waits for the person, it does not go on; nor does a plan or a goal given up
        if matches!(self.mode, Mode::Plan | Mode::Abandoned | Mode::Dropped) {
            return Ok(Phase::End(End::Done));
        }
        let notes = self.agent.work_notes(self.thread.id).await?;
        let text = notes.clone().unwrap_or_default();
        let sheet = sheet(&text);
        if let Some(g) = sheet.goal.clone() {
            if !g.ticked {
                // the Bot waits for something outside and comes back for it by itself
                if self.agent.comes_back(self.thread.id).await? {
                    return Ok(Phase::End(End::Done));
                }
                return self.stopped_with_goal_open(g, sheet, text).await;
            }
            if !g.verified && !self.ticked_at_start(&g) {
                return self.judge(Target::Goal(g, sheet, text)).await;
            }
        }
        if self.mode == Mode::Check {
            return self.judge(Target::Check(text)).await;
        }
        if self.agent.comes_back(self.thread.id).await? {
            return Ok(Phase::End(End::Done));
        }
        if self.go_on < MAX_GO_ON {
            let has_auto_job = self.agent.has_auto_wake_job(self.thread.id).await?;
            if let Some(said) = unfinished(notes.as_deref(), &self.step_text, has_auto_job) {
                return self.say_go_on(said).await;
            }
        }
        if self.go_on < MAX_GO_ON
            && self.goal.bail_pivots < MAX_BAIL_PIVOT
            && crate::goal::bail::bails(&self.step_text)
        {
            self.goal.bail_pivots += 1;
            return self
                .say_go_on(crate::words::GO_ON_BAIL_PIVOT.to_owned())
                .await;
        }
        Ok(Phase::End(End::Done))
    }

    /// Whether the goal was ticked already when the turn started (a finished goal of an earlier turn).
    fn ticked_at_start(&self, g: &Goal) -> bool {
        let start = self
            .goal
            .start
            .as_deref()
            .and_then(crate::goal::notes::goal);
        start.is_some_and(|s| s.ticked && s.text == g.text)
    }

    /// The model stopped with the goal open: it handed the work back, it has steps left, or it is done by its
    /// own account (no step left) and the check runs.
    async fn stopped_with_goal_open(
        &mut self,
        g: Goal,
        sheet: Sheet,
        notes: String,
    ) -> Result<Phase> {
        let ran = self.replies.ran();
        let (at, idle) = self.goal.idle;
        let idle = if at == ran { idle + 1 } else { 1 };
        self.goal.idle = (ran, idle);
        if idle > GOAL_IDLE {
            self.goal.idle = (ran, 0);
            return self.pause_for("stuck_goal_idle").await;
        }
        self.goal.change |= idle == GOAL_IDLE;
        if crate::goal::bail::bails(&self.step_text) {
            let said = self.with_change(goal_words::go_on_bail(&g.text));
            return self.say_go_on(said).await;
        }
        // done by its own account: checked, unless nothing changed since the last time it was told to go on
        if sheet.open.is_empty() && idle == 1 {
            return self.judge(Target::Goal(g, sheet, notes)).await;
        }
        let said = self.goal_said(&g, &sheet);
        self.say_go_on(said).await
    }

    /// The nudge toward the goal: the next step, the check's gaps, how long it has gone.
    fn goal_said(&mut self, g: &Goal, sheet: &Sheet) -> String {
        let took = crate::words::took(self.started.elapsed().as_secs());
        let next = sheet.open.first().map(String::as_str);
        let said = goal_words::go_on_goal(&g.text, next, &self.goal.gaps, &took, self.go_on + 1);
        self.with_change(said)
    }

    /// `said`, after the words that make it change its method when it is due.
    fn with_change(&mut self, said: String) -> String {
        if std::mem::take(&mut self.goal.change) {
            format!("{}\n{said}", goal_words::CHANGE_METHOD)
        } else {
            said
        }
    }

    /// Stop at the stuck card with `why`.
    async fn pause_for(&mut self, why: &'static str) -> Result<Phase> {
        self.record_step().await?;
        Ok(Phase::Paused(Pause::Stuck(why)))
    }

    /// Run the check and act on its verdict: passed ends the turn, not passed sends the gaps back, the person
    /// is asked when only they can help or the check keeps failing.
    async fn judge(&mut self, target: Target) -> Result<Phase> {
        if self.goal.checks >= MAX_CHECKS {
            self.goal.checks = 0;
            return self.pause_for("stuck_goal_verify").await;
        }
        self.goal.checks += 1;
        let scope = Scope {
            kind: if matches!(target, Target::Goal(..)) {
                "goal"
            } else {
                "check"
            },
            round: self.goal.checks,
        };
        let got = self.check_target(&target, &scope).await?;
        match got {
            Checked::Stopped => Ok(Phase::End(End::Stopped)),
            Checked::Unclear => {
                // a check that gave no verdict is not counted against the person's patience
                self.goal.checks -= 1;
                self.after_unclear(target).await
            }
            Checked::Verdict(v) if v.passed => self.passed(target).await,
            Checked::Verdict(v) if v.needs_person => self.pause_for("stuck_goal_person").await,
            Checked::Verdict(v) => self.not_passed(target, v).await,
        }
    }

    async fn check_target(&mut self, target: &Target, scope: &Scope) -> Result<Checked> {
        let prior = self.goal.gaps.clone();
        let base = Ask {
            goal: "",
            criteria: &[],
            skip: &[],
            notes: "",
            prior: &prior,
            round: scope.round,
            record: "",
            said: "",
        };
        match target {
            Target::Goal(g, sheet, notes) => {
                let ask = Ask {
                    goal: &g.text,
                    criteria: &sheet.criteria,
                    skip: &sheet.skip,
                    notes,
                    ..base
                };
                self.run_check(scope, ask).await
            }
            Target::Check(notes) => {
                let events = self.agent.db().thread_history(self.thread.id).await?;
                let (request, answer) = crate::goal::digest::before(&events, self.id);
                let goal = crate::verify_words::check_goal(&self.replies.user, &request, &answer);
                self.run_check(
                    scope,
                    Ask {
                        goal: &goal,
                        notes,
                        ..base
                    },
                )
                .await
            }
        }
    }

    /// No verdict came: an open goal goes on as without a check; anything else ends as the model left it.
    async fn after_unclear(&mut self, target: Target) -> Result<Phase> {
        match target {
            Target::Goal(g, sheet, _) if !g.ticked => {
                let said = self.goal_said(&g, &sheet);
                self.say_go_on(said).await
            }
            _ => Ok(Phase::End(End::Done)),
        }
    }

    /// The check passed: the goal is marked so in the notes, and the turn ends.
    async fn passed(&mut self, target: Target) -> Result<Phase> {
        self.goal.gaps.clear();
        self.goal.fails = 0;
        if let Target::Goal(_, _, notes) = &target
            && let Some(marked) = set_goal(notes, true, true)
        {
            self.emit("work.notes", json!({ "text": marked })).await?;
        }
        Ok(Phase::End(End::Done))
    }

    /// The check did not pass: the goal is open again and the gaps go back to the model. Two failures in a row
    /// that found different gaps make it change its method first.
    async fn not_passed(&mut self, target: Target, v: Verdict) -> Result<Phase> {
        self.goal.fails += 1;
        self.goal.change |= self.goal.fails >= 2 && v.gaps != self.goal.gaps;
        self.goal.gaps = v.gaps;
        let said = match target {
            Target::Goal(g, sheet, notes) => {
                if let Some(open) = set_goal(&notes, false, false) {
                    self.emit("work.notes", json!({ "text": open })).await?;
                }
                self.goal_said(&g, &sheet)
            }
            Target::Check(_) => {
                let said = crate::verify_words::check_failed(&self.goal.gaps);
                self.with_change(said)
            }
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
}

#[cfg(test)]
#[path = "goal_end_tests.rs"]
mod tests;
