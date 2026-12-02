//! An external agent working inside the loop (FR-loop-19): what it asks of
//! AnyBot (tools over MCP, permission questions) and what it does by itself
//! all count as steps, run through the same gate, events, step limit and
//! stuck check as the Bot's own tool calls.

use std::time::Instant;

use anybot_provider::{HostCall, PermissionAsk, ToolReply};
use serde_json::{Value, json};

use super::exec::Ran;
use super::machine::Phase;
use super::{Call, Turn};
use crate::error::Result;
use crate::tools::{GateCall, Verdict};

/// What serving one call of the agent leads to.
pub(super) enum Hosted {
    /// Carry on with the agent's turn.
    Go,
    /// The turn is over: the user stopped it or refused to go on.
    Over,
}

fn failed(text: &str) -> ToolReply {
    ToolReply {
        text: text.to_owned(),
        is_error: true,
    }
}

impl Turn<'_> {
    /// Answer one thing the agent asked for.
    pub(super) async fn serve_host(&mut self, call: HostCall) -> Result<Hosted> {
        let room = self.room().await?;
        match call {
            HostCall::Tool { name, args, reply } => {
                if !room {
                    let _ = reply.send(failed("The user stopped the turn."));
                    return Ok(Hosted::Over);
                }
                self.step += 1;
                let id = format!("acp-{}-{}", self.id, self.step);
                let call = Call {
                    id,
                    name,
                    args_json: args.to_string(),
                };
                let (hosted, answer) = match self.run_one(&call).await? {
                    Ran::Result(text, is_error) => {
                        let error = is_error.then_some(text.as_str());
                        self.tracker.record(&call.name, &call.args_json, error);
                        (Hosted::Go, ToolReply { text, is_error })
                    }
                    Ran::Stopped => (Hosted::Over, failed("The user stopped the turn.")),
                };
                let _ = reply.send(answer);
                self.after_host_step(hosted).await
            }
            HostCall::Permission { ask, reply } => {
                if !room {
                    let _ = reply.send(false);
                    return Ok(Hosted::Over);
                }
                self.step += 1;
                let (allowed, hosted) = self.ask_gate(&ask).await?;
                let _ = reply.send(allowed);
                self.after_host_step(hosted).await
            }
            HostCall::Acted { ask, reply } => {
                let _ = reply.send(room);
                if !room {
                    return Ok(Hosted::Over);
                }
                self.step += 1;
                self.note_action(&ask).await?;
                self.after_host_step(Hosted::Go).await
            }
        }
    }

    /// Whether there is room for another step: the limit card is shown when
    /// the limit is reached, and the user may add more. `false` once the
    /// user stopped or declined.
    async fn room(&mut self) -> Result<bool> {
        if *self.stop.borrow() {
            return Ok(false);
        }
        if self.step < self.allowed {
            return Ok(true);
        }
        Ok(matches!(self.step_limit().await?, Phase::Prepare))
    }

    /// After a step: the stuck check, unless the turn is over already.
    async fn after_host_step(&mut self, hosted: Hosted) -> Result<Hosted> {
        if matches!(hosted, Hosted::Over) {
            return Ok(hosted);
        }
        let Some(why) = self.tracker.stuck() else {
            return Ok(Hosted::Go);
        };
        Ok(match self.stuck(why).await? {
            Phase::End(_) => Hosted::Over,
            _ => Hosted::Go,
        })
    }

    fn host_call(&self, ask: &PermissionAsk) -> Call {
        Call {
            id: format!("acp-{}", ask.id),
            name: ask.tool.clone(),
            args_json: ask.args.to_string(),
        }
    }

    /// `tool.call` for something that is not one of AnyBot's own tools: the
    /// arguments the rules read, and the agent's title for it.
    async fn show_call(&self, call: &Call, ask: &PermissionAsk) -> Result<()> {
        let mut shown = ask.args.clone();
        if let Value::Object(map) = &mut shown {
            map.insert("title".into(), json!(ask.title));
        }
        let body = json!({ "id": call.id, "name": call.name, "args": shown });
        self.emit_step("tool.call", body).await?;
        Ok(())
    }

    /// The agent asks whether it may act: the gate decides (rules, or the
    /// approval card). Returns the answer for the agent.
    async fn ask_gate(&mut self, ask: &PermissionAsk) -> Result<(bool, Hosted)> {
        let began = Instant::now();
        let call = self.host_call(ask);
        self.show_call(&call, ask).await?;
        let gate_call = GateCall {
            bot_id: self.who,
            thread_id: self.thread.id,
            turn_id: self.id,
            step: self.step,
            call_id: call.id.clone(),
            tool: call.name.clone(),
            category: None,
            args: ask.args.clone(),
            stop: self.stop.clone(),
        };
        let gate = self.agent.toolbox().gate().clone();
        let mut stop = self.stop.clone();
        let verdict = tokio::select! {
            biased;
            _ = stop.wait_for(|v| *v) => None,
            v = gate.check(&gate_call) => Some(v),
        };
        let (outcome, text, allowed) = match verdict {
            None => ("stopped", "stopped".to_owned(), false),
            Some(Verdict::Deny(why)) => ("denied", why, false),
            Some(Verdict::Allow(_)) => {
                self.emit_step("tool.started", json!({ "id": call.id }))
                    .await?;
                ("done", String::new(), true)
            }
        };
        self.tracker.record(
            &call.name,
            &call.args_json,
            (!allowed).then_some(text.as_str()),
        );
        let ran = self.finished(&call, outcome, &text, began).await?;
        let hosted = if matches!(ran, Ran::Stopped) {
            Hosted::Over
        } else {
            Hosted::Go
        };
        Ok((allowed, hosted))
    }

    /// The agent did something without asking: shown as a finished step.
    async fn note_action(&mut self, ask: &PermissionAsk) -> Result<()> {
        let began = Instant::now();
        let call = self.host_call(ask);
        self.show_call(&call, ask).await?;
        self.emit_step("tool.started", json!({ "id": call.id }))
            .await?;
        self.tracker.record(&call.name, &call.args_json, None);
        self.finished(&call, "done", "", began).await?;
        Ok(())
    }
}
