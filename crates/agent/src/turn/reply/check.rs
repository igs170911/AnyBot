//! The check of a finished answer (FR-rule-4): a rule that finds something sends the answer back
//! to be written again (twice at most), asks the user, or only marks it.

use anybot_core::{
    MAX_MODEL_ASKS, MAX_RETRIES, TextRule, VERIFY_HINT, coded, model_question, model_says_yes,
    rewrite_hint,
};
use anybot_provider::{Message, Role};
use anybot_tools::{ModelAsk, Permit, ToolContext};
use serde_json::json;

use super::{flag_text, label, label_for_model};
use crate::ask::GatewayAsk;
use crate::error::Result;
use crate::turn::Turn;
use crate::turn::machine::{End, Phase};

/// What the user chose at the card of a rule that asks.
enum Chose {
    /// Send the answer as it is.
    Send,
    /// Write it again; the user's own words, if he gave some.
    Rewrite(Option<String>),
    /// Stopped.
    Stop,
}

impl Turn<'_> {
    /// Check the answer the model just finished. `Some` is the next phase when the answer is
    /// sent back; `None` when it goes out (marked or not).
    pub(in crate::turn) async fn check_reply(&mut self) -> Result<Option<Phase>> {
        if let Some(next) = self.check_work().await? {
            return Ok(Some(next));
        }
        let any = self
            .replies
            .rules
            .iter()
            .any(|r| r.phase == "reply" && r.how != "fix");
        if !any {
            return Ok(None);
        }
        let said = self.step_text.clone();
        let events = self
            .agent
            .db()
            .turn_tool_events(self.thread.id, self.id)
            .await?;
        let mut runs = super::runs::runs_of(&events);
        if self.replies.told_to_look {
            super::work::leave_out_seen_pages(&mut runs);
        }
        self.replies.check_unverified(&runs, &said);
        let got = self.replies.run("reply", &said);
        self.rule_errors(&got, "reply").await?;
        let mut found: Vec<TextRule> = got
            .hits
            .iter()
            .filter(|h| h.how != "fix")
            .filter_map(|h| self.replies.rules.iter().find(|r| r.id == h.rule).cloned())
            .collect();
        found.extend(self.ask_the_model(&got.text).await?);
        // the strongest first: send back, ask, mark
        found.sort_by_key(|r| match r.how.as_str() {
            "retry" => 0,
            "ask" => 1,
            _ => 2,
        });
        self.note_findings(&found).await?;
        let Some(first) = found.first().cloned() else {
            return Ok(None);
        };
        match first.how.as_str() {
            "retry" => self.send_back(&first, None).await,
            "ask" => self.ask_user(&first).await,
            _ => self.mark(&found).await.map(|()| None),
        }
    }

    /// Count the findings and write them into the activity log.
    async fn note_findings(&self, found: &[TextRule]) -> Result<()> {
        for r in found {
            let body = json!({ "rule": r.id, "phase": "reply", "how": r.how });
            self.emit("rule.hit", body).await?;
        }
        let ids = found.iter().map(|r| r.id).collect();
        self.agent.db().gate_note_hits(ids).await?;
        Ok(())
    }

    /// The `model` rules whose question the Bot's model answers yes to (a few asks per turn).
    async fn ask_the_model(&mut self, text: &str) -> Result<Vec<TextRule>> {
        let asks: Vec<TextRule> = self
            .replies
            .rules
            .iter()
            .filter(|r| r.phase == "reply" && r.cond == "model")
            .cloned()
            .collect();
        let mut yes = Vec::new();
        let model = GatewayAsk::new(self.agent.db().clone(), self.agent.inner.gateway.clone());
        for r in asks {
            if self.replies.asked >= MAX_MODEL_ASKS {
                break;
            }
            self.replies.asked += 1;
            let (system, user) = model_question(&r.param, text);
            match model.ask(self.who, &system, &user).await {
                Ok(a) if model_says_yes(&a) => yes.push(r),
                Ok(_) => {}
                Err(why) => {
                    let body =
                        json!({ "rule": r.id, "phase": "reply", "how": "error", "error": why });
                    self.emit("rule.hit", body).await?;
                }
            }
        }
        Ok(yes)
    }

    /// Send the answer back to be written again, up to twice; then it goes out with the words
    /// that it did not pass (FR-rule-4).
    async fn send_back(&mut self, r: &TextRule, said: Option<String>) -> Result<Option<Phase>> {
        if self.replies.retries >= MAX_RETRIES {
            let note = coded("rule_failed", &[("rule", &label(r))]);
            self.emit("turn.note", json!({ "text": note })).await?;
            return Ok(None);
        }
        self.replies.retries += 1;
        let goes_on = super::goes_on(r);
        // the draft is thrown away: it is not shown and not kept (the check of a change goes on after it instead)
        if !goes_on {
            self.replies.held.clear();
            self.replies.raw.truncate(self.replies.mark);
        }
        self.record_step().await?;
        let text = said.unwrap_or_else(|| {
            if goes_on {
                VERIFY_HINT.to_owned()
            } else {
                rewrite_hint(&label_for_model(r))
            }
        });
        self.emit("loop.hint", json!({ "text": text })).await?;
        self.messages.push(Message::text(Role::User, text));
        self.prompt_dirty = true;
        Ok(Some(Phase::Prepare))
    }

    /// Mark the answer with the rules that only mark.
    async fn mark(&self, found: &[TextRule]) -> Result<()> {
        for r in found {
            let note = flag_text(r);
            self.emit("turn.note", json!({ "text": note })).await?;
        }
        Ok(())
    }

    /// The card: send it anyway, or write it again (with the user's own words, if he gives some).
    async fn ask_user(&mut self, r: &TextRule) -> Result<Option<Phase>> {
        let send = coded("rule_send", &[]);
        let again = coded("rule_rewrite", &[]);
        let question = coded("rule_ask", &[("rule", &label(r))]);
        let ctx = ToolContext {
            db: self.agent.db().clone(),
            bot_id: self.who,
            thread_id: self.thread.id,
            turn_id: self.id,
            step: self.step,
            call_id: format!("rule-{}-{}-{}", self.id, self.replies.retries, r.id),
            stop: self.stop.clone(),
            permit: Permit::signed(String::new()),
            sees: false,
            more: None,
        };
        let asked = self
            .agent
            .toolbox()
            .questions()
            .ask_card(question, vec![send.clone(), again.clone()], ctx)
            .await;
        let chose = match asked {
            Ok(a) if a == send => Chose::Send,
            Ok(a) if a == again => Chose::Rewrite(None),
            Ok(own) => Chose::Rewrite(Some(own)),
            Err(_) if *self.stop.borrow() => Chose::Stop,
            Err(_) => Chose::Send,
        };
        match chose {
            Chose::Send => Ok(None),
            Chose::Stop => Ok(Some(Phase::End(End::Stopped))),
            Chose::Rewrite(own) => {
                let r = r.clone();
                self.send_back(&r, own).await
            }
        }
    }
}
