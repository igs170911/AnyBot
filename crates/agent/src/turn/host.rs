//! An external agent working inside the loop (FR-loop-19): what it asks of
//! AnyBot (tools over MCP, permission questions) and what it does by itself
//! all count as steps, run through the same gate, events, step limit and
//! stuck check as the Bot's own tool calls.

use std::time::Instant;

use anybot_provider::{
    Acting, FileEdit, HostCall, Part, PermissionAsk, ToolImage, ToolReply, is_own_tool,
};
use serde_json::{Value, json};
use tokio::sync::mpsc;

mod acp_edit;
mod blocked;

use super::exec::Ran;
use super::machine::Phase;
use super::{Call, Turn};
use crate::error::Result;
use crate::looping::{Gave, Stuck};
use anybot_tools::{GateCall, Verdict};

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
        image: None,
    }
}

impl Turn<'_> {
    /// Answer one thing the agent asked for.
    pub(super) async fn serve_host(&mut self, call: HostCall) -> Result<Hosted> {
        // a report of how a call came out is no call
        if !matches!(call, HostCall::Settled { .. }) {
            self.tracker.comes(Instant::now());
        }
        match call {
            // finishing a step that already ran is not a new step, so it never triggers the limit card
            HostCall::Settled { id, ok, edit } => {
                self.report_outcome(&format!("acp-{id}"), ok, edit).await?;
                Ok(Hosted::Go)
            }
            HostCall::Tool { name, args, reply } => {
                if !self.room().await? {
                    let _ = reply.send(failed("The user stopped the turn."));
                    return Ok(Hosted::Over);
                }
                self.serve_tool(name, args, reply).await
            }
            HostCall::Permission { ask, reply } => {
                if !self.room().await? {
                    let _ = reply.send(false);
                    return Ok(Hosted::Over);
                }
                self.step += 1;
                let (allowed, hosted) = self.ask_gate(&ask).await?;
                let _ = reply.send(allowed);
                let stuck = self.stuck_by(&ask);
                self.after_host_step(hosted, stuck).await
            }
            HostCall::Acted { ask, reply } => {
                if !self.room().await? {
                    let _ = reply.send(Acting::Stop);
                    return Ok(Hosted::Over);
                }
                self.step += 1;
                let allowed = self.acted_allowed(&ask).await?;
                let _ = reply.send(if allowed { Acting::Go } else { Acting::Guard });
                if allowed {
                    let stuck = self.stuck_by(&ask);
                    return self.after_host_step(Hosted::Go, stuck).await;
                }
                // the agent is stopped and says why; its last words still come
                Ok(Hosted::Go)
            }
        }
    }

    async fn serve_tool(
        &mut self,
        name: String,
        args: Value,
        reply: tokio::sync::oneshot::Sender<ToolReply>,
    ) -> Result<Hosted> {
        self.step += 1;
        let id = format!("acp-{}-{}", self.id, self.step);
        let call = Call {
            id,
            name,
            args_json: args.to_string(),
        };
        let (hosted, answer, stuck) = self.run_for_agent(&call).await?;
        let _ = reply.send(answer);
        self.tracker.answered(Instant::now());
        self.after_host_step(hosted, stuck).await
    }

    /// Run a call of one of AnyBot's own tools for the agent: its answer, and what being stuck calls for after it.
    async fn run_for_agent(&mut self, call: &Call) -> Result<(Hosted, ToolReply, Option<Stuck>)> {
        let Ran::Result(mut text, is_error, picture, kind) = self.run_one(call).await? else {
            return Ok((Hosted::Over, failed("The user stopped the turn."), None));
        };
        let gave = Gave {
            text: &text,
            failed: is_error,
            kind,
        };
        self.tracker
            .record_gave(&call.name, &call.args_json, gave, false);
        let stuck = self.tracker.verdict();
        // going round in circles: told to change its way with the result, as the Bot's own model is
        if let Some(Stuck::Change(why)) = stuck {
            let said = self.tracker.change_hint(why);
            self.emit("loop.hint", json!({ "text": said })).await?;
            text = format!("{text}\n\n{said}");
        }
        let image = match picture {
            Some(Part::Image { mime, data, .. }) => Some(ToolImage { mime, data }),
            _ => None,
        };
        let answer = ToolReply {
            text,
            is_error,
            image,
        };
        Ok((Hosted::Go, answer, stuck))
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

    /// Count a step the agent does itself. Its report of a call of AnyBot's own tool is not one: that call is counted
    /// when it comes, and counted twice, two of them in a row would look like going back and forth.
    fn count_step(&mut self, call: &Call, ask: &PermissionAsk, error: Option<&str>) {
        if !is_own_tool(&ask.title) {
            self.tracker
                .record(&call.name, &call.args_json, error, false);
        }
    }

    /// What being stuck calls for after a step the agent does itself: there is no result of ours to tell it with.
    fn stuck_by(&mut self, ask: &PermissionAsk) -> Option<Stuck> {
        (!is_own_tool(&ask.title))
            .then(|| self.tracker.verdict())
            .flatten()
    }

    /// After a step: the card when the agent is stuck and was told already, unless the turn is over.
    async fn after_host_step(&mut self, hosted: Hosted, stuck: Option<Stuck>) -> Result<Hosted> {
        if matches!(hosted, Hosted::Over) {
            return Ok(hosted);
        }
        let Some(Stuck::Ask(why)) = stuck else {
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
        let step = self.plan_step(&call.id, &call.name, &ask.args).await?;
        let body = json!({ "id": call.id, "name": call.name, "args": shown, "step": step });
        self.emit_step("tool.call", body).await?;
        Ok(())
    }

    /// The agent asks whether it may act: the gate decides (rules, or the
    /// approval card). Returns the answer for the agent.
    async fn ask_gate(&mut self, ask: &PermissionAsk) -> Result<(bool, Hosted)> {
        let began = Instant::now();
        let call = self.host_call(ask);
        self.show_call(&call, ask).await?;
        let gate_call = self.gate_call_of(&call, ask);
        let gate = self.agent.toolbox().gate().clone();
        let mut stop = self.stop.clone();
        // while a plan is written nothing that acts is allowed (/plan)
        let refused = self.plan_refusal(&call.name, &ask.args);
        let planning = refused.is_some();
        let verdict = match refused {
            Some(why) => Some(Verdict::Deny(why)),
            None => tokio::select! {
                biased;
                _ = stop.wait_for(|v| *v) => None,
                v = gate.check(&gate_call) => Some(v),
            },
        };
        let (outcome, text) = match verdict {
            Some(Verdict::Allow(_)) => {
                self.count_step(&call, ask, None);
                self.allowed_to_run(call, began).await?;
                return Ok((true, Hosted::Go));
            }
            None => ("stopped", "stopped".to_owned()),
            Some(Verdict::Deny(why)) => {
                // not the person's refusal: AnyBot blocked it without asking
                let blocked = if planning {
                    Some("plan")
                } else {
                    gate.block_why(&gate_call).await
                };
                if let Some(code) = blocked {
                    self.tell_blocked(ask, code).await?;
                }
                ("denied", why)
            }
        };
        self.count_step(&call, ask, Some(text.as_str()));
        let ran = self.finished(&call, outcome, &text, began).await?;
        let hosted = if matches!(ran, Ran::Stopped) {
            Hosted::Over
        } else {
            Hosted::Go
        };
        Ok((false, hosted))
    }

    /// The agent may act: it is shown as running until the agent reports how
    /// it came out. The loop does not know the outcome before then (S-5).
    async fn allowed_to_run(&mut self, call: Call, began: Instant) -> Result<()> {
        self.emit_step("tool.started", json!({ "id": call.id }))
            .await?;
        self.awaiting.insert(call.id.clone(), (call, began));
        Ok(())
    }

    /// The agent reported how a call it was allowed to make came out.
    async fn report_outcome(&mut self, id: &str, ok: bool, edit: Option<FileEdit>) -> Result<()> {
        let Some((call, began)) = self.awaiting.remove(id) else {
            return Ok(());
        };
        let outcome = if ok { "done" } else { "failed" };
        // a file the agent changed shows like one the edit tool changed
        let detail = match (ok, edit, std::env::home_dir()) {
            (true, Some(edit), Some(home)) => {
                let work = anybot_tools::paths::work_dir(
                    self.agent.db(),
                    self.who,
                    Some(self.thread.id),
                    &home,
                )
                .await;
                acp_edit::detail(&work, &home, &edit)
            }
            _ => None,
        };
        self.finished_ran(&call, outcome, "", detail, began).await?;
        Ok(())
    }

    /// Reports the agent sent just before the attempt ended, still queued.
    pub(super) async fn report_queued(
        &mut self,
        host_rx: &mut mpsc::Receiver<HostCall>,
    ) -> Result<()> {
        while let Ok(call) = host_rx.try_recv() {
            if let HostCall::Settled { id, ok, edit } = call {
                self.report_outcome(&format!("acp-{id}"), ok, edit).await?;
            }
        }
        Ok(())
    }

    /// Calls the agent was allowed to make and never reported on: their
    /// outcome is unknown, so they may have changed things.
    pub(super) async fn close_unseen(&mut self) -> Result<()> {
        for (_, (call, began)) in std::mem::take(&mut self.awaiting) {
            self.finished_ran(&call, "unknown", crate::words::NOT_REPORTED, None, began)
                .await?;
        }
        Ok(())
    }

    fn gate_call_of(&self, call: &Call, ask: &PermissionAsk) -> GateCall {
        GateCall {
            bot_id: self.who,
            thread_id: self.thread.id,
            turn_id: self.id,
            step: self.step,
            call_id: call.id.clone(),
            tool: call.name.clone(),
            category: None,
            args: ask.args.clone(),
            stop: self.stop.clone(),
        }
    }

    /// The agent did something without asking. When the rules would have let
    /// it run at once, it only touched the agent's own working folder (or its
    /// own sandbox kept it there), or it only read and no rule blocks that
    /// outright, it is shown as a finished step (`true`); otherwise it is
    /// shown as refused and the agent is stopped (`false`). A read cannot be
    /// taken back, and agents (Cursor) read without asking, so stopping them
    /// after it protects nothing and only cuts their work.
    async fn acted_allowed(&mut self, ask: &PermissionAsk) -> Result<bool> {
        let began = Instant::now();
        let call = self.host_call(ask);
        self.show_call(&call, ask).await?;
        let gate = self.agent.toolbox().gate().clone();
        let gc = self.gate_call_of(&call, ask);
        let allowed = ask.own
            || gate.would_allow(&gc).await
            || (only_reads(&ask.tool) && !gate.would_block(&gc).await);
        self.count_step(&call, ask, None);
        if allowed {
            self.allowed_to_run(call, began).await?;
        } else {
            let why = "the agent did this without asking, and the rules would not allow it unasked";
            self.replies.guarded = true;
            self.finished(&call, "denied", why, began).await?;
        }
        Ok(allowed)
    }
}

/// Tools an agent's unasked step is mapped to that only read: a file read, or
/// a read or search the rules cannot name (`acp_read`, `acp_search`).
fn only_reads(tool: &str) -> bool {
    matches!(tool, "read_file" | "acp_read" | "acp_search")
}
