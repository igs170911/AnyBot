//! The two cards that stop the loop and ask the user: the step limit
//! (FR-loop-8) and being stuck (FR-loop-9, 「卡住了怎麼辦」).

use std::time::Duration;

use anybot_provider::{Message, Part, Role};
use serde_json::json;
use tokio::sync::oneshot;

use super::Turn;
use super::machine::{End, Phase};
use crate::agent::{Decision, lock};
use crate::error::Result;
use crate::looping::{Analysis, StuckAction, analysis_request, ask_text, hint_for, parse_analysis};

/// How long a card waits for an answer (the same as an approval card).
pub(crate) const WAIT: Duration = Duration::from_secs(30 * 60);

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
        let body = json!({ "kind": "limit", "steps": self.step, "limit": self.allowed });
        let rx = self.arm();
        self.emit("loop.paused", body).await?;
        let (end, label) = match self.wait_decision(rx).await {
            Waited::Answer(Decision::Stop) => (Some(End::Stopped), "stop"),
            Waited::Answer(_) => (None, "continue"),
            Waited::Stopped => return Ok(Phase::End(End::Stopped)),
            Waited::TimedOut => return Ok(Phase::End(End::TimedOut)),
        };
        self.resolved("limit", label).await?;
        if let Some(end) = end {
            return Ok(Phase::End(end));
        }
        self.allowed = self.allowed.saturating_add(self.set.max_steps);
        Ok(Phase::Prepare)
    }

    /// Ask the model to think about being stuck, then show the card (or try
    /// the first method alone, if the Bot is set to change its own way).
    pub(super) async fn stuck(&mut self, why: &'static str) -> Result<Phase> {
        if self.set.stuck_action == StuckAction::Stop {
            let message =
                anybot_core::coded("stuck_stopped", &[("why", &anybot_core::coded(why, &[]))]);
            return Ok(Phase::End(End::Failed("stuck".into(), message)));
        }
        let Some(a) = self.analyze().await? else {
            return Ok(Phase::End(End::Stopped));
        };
        if self.set.stuck_action == StuckAction::Switch && !self.auto_tried && !a.methods.is_empty()
        {
            self.auto_tried = true;
            let text = hint_for(Some((0, &a.methods[0])), None);
            self.emit("loop.auto", json!({ "text": text })).await?;
            self.add_hint(text).await?;
            return Ok(Phase::Prepare);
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
            Waited::Answer(Decision::Teach(t) | Decision::Answer(t)) => {
                (hint_for(None, Some(&t)), "teach")
            }
            Waited::Answer(Decision::Continue) => (hint_for(None, None), "continue"),
            Waited::Stopped => return Ok(Phase::End(End::Stopped)),
            Waited::TimedOut => return Ok(Phase::End(End::TimedOut)),
        };
        self.resolved("stuck", label).await?;
        if label == "stop" {
            return Ok(Phase::End(End::Stopped));
        }
        self.add_hint(text).await?;
        Ok(Phase::Prepare)
    }

    /// Tell the model something as if it came after the last results, and
    /// start counting repeats again.
    async fn add_hint(&mut self, text: String) -> Result<()> {
        self.emit("loop.hint", json!({ "text": text })).await?;
        match self.messages.last_mut() {
            Some(m) if m.role == Role::User => m.content.push(Part::Text(text)),
            _ => self.messages.push(Message::text(Role::User, text)),
        }
        self.prompt_dirty = true;
        self.tracker.reset();
        Ok(())
    }

    /// One call to the model without tools, asking it to write down where it
    /// is stuck. `None` if the user stopped meanwhile.
    async fn analyze(&mut self) -> Result<Option<Analysis>> {
        let Some(m) = self.model().cloned() else {
            return Ok(Some(Analysis::default()));
        };
        let req = analysis_request(&m.model, &self.messages);
        let gateway = self.agent.inner.gateway.clone();
        let mut stop = self.stop.clone();
        let got = tokio::select! {
            biased;
            _ = stop.wait_for(|v| *v) => return Ok(None),
            r = ask_text(&gateway, m.provider_id, req) => r,
        };
        Ok(Some(match got {
            Ok(t) => parse_analysis(&t),
            Err(e) => Analysis {
                summary: anybot_core::coded("stuck_no_analysis", &[("why", &e.message)]),
                ..Analysis::default()
            },
        }))
    }
}
