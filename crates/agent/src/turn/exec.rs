//! Running one tool call: through the gate (FR-loop-4), with an event before
//! it starts and one when it ends (FR-loop-17).

use std::sync::Arc;
use std::time::Instant;

use anybot_core::tool_error::{ToolErrorKind, classify};
use anybot_store::NewEvent;
use serde_json::{Value, json};

use super::{Call, Turn, ms};
use crate::error::Result;
use crate::interject::thread_event;
use crate::projection::queue_of;
use anybot_tools::{GateCall, Permit, Tool, ToolContext, Verdict, clip, clipped};

mod unresolved;

/// What the gate made of a call.
pub(super) enum Admit {
    /// It will not run: how it ended, and whether the gate refused it.
    Over(Ran, bool),
    /// The gate let it through.
    Go(Ready),
}

/// A call the gate let through, waiting to run.
pub(super) struct Ready {
    pub call: Call,
    pub tool: Arc<dyn Tool>,
    pub args: Value,
    pub permit: Permit,
    pub began: Instant,
    /// The file the call works on, for the order its calls run in.
    pub resource: Option<super::footprint::Resource>,
}

/// How one call came to an end.
pub(super) enum Ran {
    /// A result for the model: its text, whether it is an error, the picture it
    /// took (#555), and its structured failure category when it failed (`INV-err-1`).
    Result(
        String,
        bool,
        Option<anybot_provider::Part>,
        Option<ToolErrorKind>,
    ),
    /// The user pressed stop.
    Stopped,
}

struct Finish<'a> {
    outcome: &'a str,
    text: &'a str,
    detail: Option<Value>,
    error_kind: Option<ToolErrorKind>,
    began: Instant,
    ran: bool,
}

impl Turn<'_> {
    /// `tool.finished`: how a call ended, and what the model is told.
    pub(super) async fn finished(
        &self,
        call: &Call,
        outcome: &str,
        text: &str,
        began: Instant,
    ) -> Result<Ran> {
        self.finished_with(
            call,
            Finish {
                outcome,
                text,
                detail: None,
                error_kind: None,
                began,
                ran: false,
            },
        )
        .await
    }

    /// `tool.finished` for a call that ran (its step counts for what comes after it).
    pub(super) async fn finished_ran(
        &self,
        call: &Call,
        outcome: &str,
        text: &str,
        detail: Option<Value>,
        began: Instant,
    ) -> Result<Ran> {
        self.finished_with(
            call,
            Finish {
                outcome,
                text,
                detail,
                error_kind: None,
                began,
                ran: true,
            },
        )
        .await
    }

    /// `tool.finished` for a call that produced a [`anybot_tools::ToolOutput`].
    pub(super) async fn finished_output(
        &self,
        call: &Call,
        outcome: &str,
        out: anybot_tools::ToolOutput,
        began: Instant,
    ) -> Result<Ran> {
        self.finished_with(
            call,
            Finish {
                outcome,
                text: &out.text,
                detail: out.detail,
                error_kind: out.error_kind,
                began,
                ran: true,
            },
        )
        .await
    }

    async fn finished_with(&self, call: &Call, f: Finish<'_>) -> Result<Ran> {
        // every result passes the secret filter here, whatever tool made it (FR-sec-11)
        let db = self.agent.db();
        let (text, detail) = self.agent.toolbox().redact(db, f.text, f.detail).await;
        self.replies.count_run();
        let text = self.read_result_rules(text).await?;
        // a result cut here is partial: a check that read only part of it checks nothing (INV-tool-4)
        let cut = clipped(&text);
        let text = clip(&text);
        let err_kind = (!matches!(f.outcome, "done" | "stopped"))
            .then(|| f.error_kind.unwrap_or_else(|| classify(f.outcome, &text)));
        let mut body = json!({
            "id": call.id,
            "name": call.name,
            "outcome": f.outcome,
            "text": text,
            "duration_ms": ms(f.began),
        });
        if let Some(kind) = err_kind {
            body["error_kind"] = json!(kind.as_str());
        }
        if cut {
            body["truncated"] = json!(true);
        }
        let picture = self.picture_of(detail.as_ref(), &text).await?;
        if let Some(d) = detail {
            body["detail"] = d;
        }
        if f.ran
            && let Some(p) = self.progress_of(&call.id, f.outcome, &text)
        {
            body["progress"] = p;
        }
        let ended_at = self.emit_step("tool.finished", body).await?;
        self.end_step(&call.id, f.ran.then_some(ended_at));
        Ok(match f.outcome {
            "stopped" => Ran::Stopped,
            other => Ran::Result(text, other != "done", picture, err_kind),
        })
    }

    /// One call on its own, start to end (a call an external agent asks for).
    pub(super) async fn run_one(&self, call: &Call) -> Result<Ran> {
        match self.admit(call).await? {
            Admit::Over(ran, _) => Ok(ran),
            Admit::Go(ready) => self.execute(ready).await,
        }
    }

    /// Name the call and ask the gate (FR-loop-4). The gate answers one call
    /// at a time: an approval card is shown for one call at a time.
    pub(super) async fn admit(&self, call: &Call) -> Result<Admit> {
        // started while the model was writing it: it has been through the gate, and has its call and start events
        if let Some(run) = self.early_take(&call.id) {
            return Ok(Admit::Over(self.early_finish(call, run).await?, false));
        }
        let began = Instant::now();
        let tool = self.tools.iter().find(|t| t.name() == call.name).cloned();
        let schema = tool.as_ref().map_or(Value::Null, |t| t.schema());
        let (mut args, refusal) = super::args::read(&call.args_json, &schema);
        // which machine the call is for goes into its arguments before anyone judges it (FR-mach-11)
        let placed = self.place(&call.name, &mut args).await;
        let shown = if args.is_null() {
            json!(call.args_json)
        } else {
            args.clone()
        };
        let mut body = json!({ "id": call.id, "name": call.name, "args": shown });
        if let Some(kind) = tool.as_ref().and_then(|t| t.kind()) {
            body["kind"] = json!(kind);
        }
        body["step"] = self.plan_step(&call.id, &call.name, &args).await?;
        self.emit_step("tool.call", body).await?;
        let over = |ran| Ok(Admit::Over(ran, false));
        if let Err(text) = placed {
            return over(self.finished(call, "failed", &text, began).await?);
        }
        let Some(tool) = tool else {
            let text = crate::words::no_such_tool(&call.name);
            return over(self.finished(call, "failed", &text, began).await?);
        };
        if let Some(text) = refusal {
            return over(self.finished(call, "failed", &text, began).await?);
        }
        if let Some(refused) = self
            .refused_before_gate(call, tool.kind(), &args, began)
            .await?
        {
            return Ok(refused);
        }
        let ask = GateCall {
            bot_id: self.who,
            thread_id: self.thread.id,
            turn_id: self.id,
            step: self.step,
            call_id: call.id.clone(),
            tool: call.name.clone(),
            category: anybot_tools::gate_category(&*tool),
            args: args.clone(),
            stop: self.stop.clone(),
        };
        let gate = self.agent.toolbox().gate().clone();
        let mut stop = self.stop.clone();
        let verdict = tokio::select! {
            biased;
            _ = stop.wait_for(|v| *v) => None,
            v = gate.check(&ask) => Some(v),
        };
        match verdict {
            None => over(
                self.finished(call, "stopped", crate::words::STOPPED, began)
                    .await?,
            ),
            Some(Verdict::Deny(why)) => {
                let text = crate::words::denied(&why);
                let ran = self.finished(call, "denied", &text, began).await?;
                Ok(Admit::Over(ran, true))
            }
            Some(Verdict::Allow(permit)) => {
                let resource = self.resource_of(&args).await;
                Ok(Admit::Go(Ready {
                    call: call.clone(),
                    tool,
                    args,
                    permit,
                    began,
                    resource,
                }))
            }
        }
    }

    /// The refusals that come before the gate is asked: the plan, the notes, a call repeated
    /// again and again (#564), and an operation an earlier turn never saw end (R-D).
    async fn refused_before_gate(
        &self,
        call: &Call,
        kind: Option<&str>,
        args: &Value,
        began: Instant,
    ) -> Result<Option<Admit>> {
        let over = |ran| Ok(Some(Admit::Over(ran, false)));
        if let Some(text) = self.plan_refusal(&call.name, args) {
            return over(self.finished(call, "denied", &text, began).await?);
        }
        if let Some(text) = self.notes_refusal(&call.name, args).await? {
            return over(self.finished(call, "denied", &text, began).await?);
        }
        if self.tracker.refuses(&call.name, &call.args_json) {
            let text = crate::words::REPEAT_REFUSED;
            return over(self.finished(call, "failed", text, began).await?);
        }
        if let Some(text) = self.unresolved_refusal(kind, &call.name, args).await? {
            return over(self.finished(call, "failed", &text, began).await?);
        }
        Ok(None)
    }

    /// Run a call the gate let through.
    pub(super) async fn execute(&self, r: Ready) -> Result<Ran> {
        let call = &r.call;
        self.emit_step("tool.started", json!({ "id": call.id }))
            .await?;
        let out = self.invoke(call, &r.tool, r.args, r.permit).await;
        match out {
            None => {
                self.finished(call, "stopped", crate::words::STOPPED, r.began)
                    .await
            }
            Some(o) => {
                let outcome = if o.is_error { "failed" } else { "done" };
                self.finished_output(call, outcome, o, r.began).await
            }
        }
    }

    /// Run `tool` with `args`, on the machine the arguments name; `None` when the user stopped it.
    pub(super) async fn invoke(
        &self,
        call: &Call,
        tool: &Arc<dyn Tool>,
        args: Value,
        permit: Permit,
    ) -> Option<anybot_tools::ToolOutput> {
        let sees = self.sees().await;
        let ctx = ToolContext {
            db: self.agent.db().clone(),
            bot_id: self.who,
            thread_id: self.thread.id,
            turn_id: self.id,
            step: self.step,
            call_id: call.id.clone(),
            stop: self.stop.clone(),
            permit,
            sees,
            more: None,
        };
        let mut stop = self.stop.clone();
        let machines = self.agent.toolbox().machines();
        let hand = super::place::hand_of(&args).filter(|_| machines.remote(&call.name));
        tokio::select! {
            biased;
            _ = stop.wait_for(|v| *v) => None,
            o = async {
                match hand {
                    Some(id) => machines.run(id, &call.name, args, ctx).await,
                    None => tool.run(args, ctx).await,
                }
            } => Some(o),
        }
    }

    /// Whether the model in use takes pictures: not known to refuse them, and pictures not taken out of this turn (#697).
    pub(super) async fn sees(&self) -> bool {
        let Some(m) = self.model() else {
            return false;
        };
        !self.strip
            && !self
                .agent
                .db()
                .is_no_vision(m.provider_id, &m.model)
                .await
                .unwrap_or(true)
    }

    /// The picture a result carries (`detail`), as the model is given it (#555).
    pub(super) async fn picture_of(
        &self,
        detail: Option<&Value>,
        text: &str,
    ) -> Result<Option<anybot_provider::Part>> {
        let Some(d) = detail else {
            return Ok(None);
        };
        let Some(id) = crate::prompt::shots::picture_id(d) else {
            return Ok(None);
        };
        let short = crate::prompt::shots::words_fall_short(text, d);
        Ok(crate::prompt::shots::read(self.agent.db(), id)
            .await?
            .map(|(bytes, mime)| crate::prompt::shots::picture(id, &mime, bytes, short)))
    }

    /// A call not run because the gate refused an earlier one of the step:
    /// it still gets a result, so no call is left without one.
    pub(super) async fn cancelled(&self, call: &Call) -> Result<Ran> {
        let args = serde_json::from_str(&call.args_json).unwrap_or_else(|_| json!(call.args_json));
        let step = self.plan_step(&call.id, &call.name, &args).await?;
        let body = json!({ "id": call.id, "name": call.name, "args": args, "step": step });
        self.emit_step("tool.call", body).await?;
        self.end_step(&call.id, None);
        let text = crate::words::CANCELLED_AFTER_DENY;
        let body = json!({
            "id": call.id,
            "name": call.name,
            "outcome": "stopped",
            "cancelled": true,
            "text": text,
            "duration_ms": 0,
        });
        self.emit_step("tool.finished", body).await?;
        Ok(Ran::Result(text.to_owned(), true, None, None))
    }

    /// Read the 「立刻插話」 messages that arrived during the step (FR-loop-6):
    /// they become messages of the conversation and go to the model with the
    /// step's results. The running step is never cut short.
    pub(super) async fn read_interjections(&mut self) -> Result<Vec<String>> {
        let db = self.agent.db();
        let events = db.thread_interjections(self.thread.id).await?;
        let mut said = Vec::new();
        for q in queue_of(&events).into_iter().filter(|q| q.now) {
            let promoted = json!({ "queue_seq": q.seq });
            db.append(thread_event(self.thread, "interject.promoted", &promoted))
                .await?;
            let mut body = json!({ "text": q.text, "from_queue": q.seq, "interjected": true });
            if !q.attachments.is_empty() {
                body["attachments"] = json!(q.attachments);
            }
            if let Some(c) = &q.canvas {
                body["canvas"] = c.clone();
            }
            if q.voice {
                body["voice"] = json!(true);
            }
            let e: NewEvent = thread_event(self.thread, "chat.user", &body);
            let seq = db.append(e).await?;
            said.push(crate::words::interjected(&q.text));
            // it brings memory like any message (FR-mem-18)
            let found =
                super::carry::keep_for(self.agent, self.thread, self.who, seq, &q.text).await?;
            if !found.trim().is_empty() {
                said.push(crate::words::memory_found(&found));
            }
        }
        Ok(said)
    }

    /// Whether a background command ended on its own and was not told yet.
    pub(super) async fn job_ended_waits(&self) -> Result<bool> {
        let n = self.agent.job_notice(self.thread.id).await?;
        Ok(n.is_some_and(|n| !n.ended.is_empty()))
    }

    /// Whether a 「立刻插話」 message waits to be read.
    pub(super) async fn interjection_waits(&self) -> Result<bool> {
        let events = self.agent.db().thread_interjections(self.thread.id).await?;
        Ok(queue_of(&events).iter().any(|q| q.now))
    }
}
