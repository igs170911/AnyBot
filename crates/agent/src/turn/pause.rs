//! The two cards that stop the loop and ask the user: the step limit
//! (FR-loop-8) and being stuck (FR-loop-9, 「卡住了怎麼辦」).

use std::time::Duration;

use anybot_provider::{Message, Part, ProviderError, Request, Role, Usage};
use serde_json::json;
use tokio::sync::oneshot;

use super::Turn;
use super::machine::{End, Phase};
use crate::agent::{Decision, lock};
use crate::error::Result;
use crate::looping::{
    Analysis, analysis_in_turn, analysis_request, hint_for, parse_analysis, written_analysis,
};
use crate::meter::{Meter, add};

/// How long a card waits for an answer (the same as an approval card).
pub(crate) const WAIT: Duration = Duration::from_secs(30 * 60);

/// How often a turn goes on with its own idea before the stuck card is shown at all.
const AT_ONCE: u32 = anybot_core::limits::TURN_OWN_WAY_AT_ONCE;
/// The same, counted together with the times nobody answered the card.
const UNANSWERED: u32 = anybot_core::limits::TURN_OWN_WAY_MAX;

/// Why the loop is paused.
pub(super) enum Pause {
    /// The step limit was reached.
    Limit,
    /// The same thing keeps happening: why.
    Stuck(&'static str),
}

/// What came of waiting at a card.
enum Waited {
    Answer(Decision),
    Stopped,
    TimedOut,
}

impl Turn<'_> {
    pub(super) async fn pause(&mut self, p: Pause) -> Result<Phase> {
        match p {
            Pause::Limit => self.step_limit().await,
            Pause::Stuck(why) => self.stuck(why).await,
        }
    }

    /// Get ready for the user's answer. Done before the card's event is
    /// written, so an answer given the moment the card shows is not lost.
    fn arm(&self) -> oneshot::Receiver<Decision> {
        let (tx, rx) = oneshot::channel();
        *lock(&self.active.decision) = Some(tx);
        rx
    }

    /// Wait for the user's answer, for the user to stop, or for the time to run out.
    async fn wait_decision(&mut self, rx: oneshot::Receiver<Decision>) -> Waited {
        let timeout = *lock(&self.agent.inner.pause_wait);
        let mut stop = self.stop.clone();
        tokio::select! {
            biased;
            _ = stop.wait_for(|v| *v) => Waited::Stopped,
            got = rx => got.map_or(Waited::Stopped, Waited::Answer),
            () = tokio::time::sleep(timeout) => Waited::TimedOut,
        }
    }

    async fn resolved(&self, kind: &str, decision: &str) -> Result<()> {
        self.emit(
            "loop.resolved",
            json!({ "kind": kind, "decision": decision }),
        )
        .await?;
        Ok(())
    }

    /// 「已經做了 N 步，要繼續嗎？」
    pub(super) async fn step_limit(&mut self) -> Result<Phase> {
        // a goal set with /goal is done to the end: the limit grows by itself while it is open
        let notes = self.agent.work_notes(self.thread.id).await?;
        let planning = self.mode == crate::goal::mode::Mode::Plan;
        if !planning && super::go_on::open_goal(notes.as_deref()).is_some() {
            self.allowed = self.allowed.saturating_add(self.set.max_steps.max(1));
            return Ok(Phase::Prepare);
        }
        let body = json!({ "kind": "limit", "steps": self.step, "limit": self.allowed });
        let rx = self.arm();
        self.emit("loop.paused", body).await?;
        let decision = match self.wait_decision(rx).await {
            Waited::Answer(d) => d,
            Waited::Stopped => return Ok(Phase::End(End::Stopped)),
            Waited::TimedOut => return Ok(Phase::End(End::TimedOut)),
        };
        if decision == Decision::Stop {
            self.resolved("limit", "stop").await?;
            return Ok(Phase::End(End::Stopped));
        }
        self.resolved("limit", "continue").await?;
        match decision {
            Decision::Teach(t) | Decision::Answer(t) => {
                self.add_hint(hint_for(None, Some(&t))).await?;
            }
            // their message is in the log, so only what the model reads now lacks it
            Decision::Said(t) => self.tell(crate::words::interjected(&t)),
            Decision::Continue | Decision::Method(_) | Decision::Stop => {}
        }
        self.allowed = self.allowed.saturating_add(self.set.max_steps);
        Ok(Phase::Prepare)
    }

    /// Ask the model to think about being stuck, then show the card: the
    /// user picks a method, teaches, or stops it there.
    pub(super) async fn stuck(&mut self, why: &'static str) -> Result<Phase> {
        let Some(a) = self.analyze().await? else {
            return Ok(Phase::End(End::Stopped));
        };
        // the Bot tries its own first idea before the person is asked, once a turn
        let own = own_way(&a).filter(|_| why != "stuck_goal_person");
        if let Some(m) = own.filter(|_| self.tracker.helps_itself(AT_ONCE)) {
            return self.help_itself(m).await;
        }
        let body = json!({
            "kind": "stuck",
            "reason": anybot_core::coded(why, &[]),
            "summary": a.summary,
            "tried": a.tried,
            "why": a.why,
            "methods": a.methods,
            "need": a.need,
        });
        let rx = self.arm();
        self.emit("loop.paused", body).await?;
        let (text, label) = match self.wait_decision(rx).await {
            Waited::Answer(Decision::Stop) => ("".to_owned(), "stop"),
            Waited::Answer(Decision::Method(i)) => {
                let m = a.methods.get(i).map_or("", String::as_str);
                (hint_for(Some((i, m)), None), "method")
            }
            Waited::Answer(Decision::Teach(t) | Decision::Answer(t) | Decision::Said(t)) => {
                (hint_for(None, Some(&t)), "teach")
            }
            Waited::Answer(Decision::Continue) => (hint_for(None, None), "continue"),
            Waited::Stopped => return Ok(Phase::End(End::Stopped)),
            // nobody came: its next idea is better than stopping there, once more
            Waited::TimedOut => match own.filter(|_| self.tracker.helps_itself(UNANSWERED)) {
                Some(m) => {
                    self.resolved("stuck", "method").await?;
                    return self.help_itself(m).await;
                }
                None => return Ok(Phase::End(End::TimedOut)),
            },
        };
        self.resolved("stuck", label).await?;
        if label == "stop" {
            return Ok(Phase::End(End::Stopped));
        }
        self.add_hint(text).await?;
        Ok(Phase::Prepare)
    }

    /// Go on with the first method of its own analysis; a note under the answer says so.
    async fn help_itself(&mut self, method: &str) -> Result<Phase> {
        let text = anybot_core::coded("note_stuck_own_way", &[("method", method)]);
        self.emit("turn.note", json!({ "text": text })).await?;
        self.add_hint(hint_for(Some((0, method)), None)).await?;
        Ok(Phase::Prepare)
    }

    /// Tell the model something as if it came after the last results, and
    /// start counting repeats again.
    pub(super) async fn add_hint(&mut self, text: String) -> Result<()> {
        self.emit("loop.hint", json!({ "text": text })).await?;
        self.tell(text);
        Ok(())
    }

    /// [`Self::add_hint`] for words the log has already.
    fn tell(&mut self, text: String) {
        match self.messages.last_mut() {
            Some(m) if m.role == Role::User => m.content.push(Part::Text(text)),
            _ => self.messages.push(Message::text(Role::User, text)),
        }
        self.prompt_dirty = true;
        self.tracker.reset();
    }

    /// Ask the model to write down where it is stuck: first like a step of this turn, so the
    /// conversation is read from the cache, and without tools when that brought no analysis (it
    /// called a tool instead). `None` if the user stopped meanwhile.
    async fn analyze(&mut self) -> Result<Option<Analysis>> {
        let Some(m) = self.model().cloned() else {
            return Ok(Some(Analysis::default()));
        };
        let messages = self.as_read_by(&m).await?;
        let alone = analysis_request(&m.model, &messages);
        // an external agent keeps its own conversation: it is only asked apart from it
        let service = self.agent.db().get_provider(m.provider_id).await?;
        let in_turn = service.is_some_and(|p| p.protocol != "acp").then(|| {
            let (tools, session) = (self.tool_defs(), self.session_key());
            analysis_in_turn(&m.model, &messages, tools, self.thinking(&m), session)
        });
        let meter = self.meter("stuck");
        let mut stop = self.stop.clone();
        let (got, used) = tokio::select! {
            biased;
            _ = stop.wait_for(|v| *v) => return Ok(None),
            r = ask_analysis(&meter, m.provider_id, in_turn, alone) => r,
        };
        self.add_aux_usage(used);
        Ok(Some(got.unwrap_or_else(|e| Analysis {
            summary: anybot_core::coded("stuck_no_analysis", &[("why", &e.message)]),
            ..Analysis::default()
        })))
    }
}

/// The first method of the analysis, when it says nothing is needed of the person.
fn own_way(a: &Analysis) -> Option<&str> {
    let m = a.methods.first().map(|m| m.trim())?;
    (a.need.trim().is_empty() && !m.is_empty()).then_some(m)
}

/// The analysis the model gives to `in_turn`, or else to `alone`, and what asking used.
async fn ask_analysis(
    meter: &Meter,
    provider_id: i64,
    in_turn: Option<Request>,
    alone: Request,
) -> (std::result::Result<Analysis, ProviderError>, Usage) {
    let mut used = Usage::default();
    if let Some(req) = in_turn {
        let got = meter.ask(provider_id, req, None).await;
        add(&mut used, got.used);
        if let Some(a) = got.words().ok().and_then(|t| written_analysis(&t)) {
            return (Ok(a), used);
        }
    }
    let got = meter.ask(provider_id, alone, None).await;
    add(&mut used, got.used);
    (got.words().map(|t| parse_analysis(&t)), used)
}
