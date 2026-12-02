//! Running the tools of a step: each one through the gate (FR-loop-4), with
//! an event before it starts and one when it ends (FR-loop-17).

use std::time::Instant;

use anybot_provider::Part;
use anybot_store::NewEvent;
use serde_json::{Value, json};

use super::machine::{End, Phase};
use super::{Call, Turn, ms};
use crate::error::Result;
use crate::interject::thread_event;
use crate::projection::queue_of;
use anybot_tools::{GateCall, ToolContext, Verdict, clip};

/// How one call came to an end.
pub(super) enum Ran {
    /// A result for the model: its text and whether it is an error.
    Result(String, bool),
    /// The user pressed stop.
    Stopped,
}

impl Turn<'_> {
    /// Run the calls of the step in order.
    pub(super) async fn run_tools(&mut self, calls: Vec<Call>) -> Result<Phase> {
        let mut results = Vec::new();
        for call in calls {
            match self.run_one(&call).await? {
                Ran::Result(content, is_error) => {
                    let error = is_error.then_some(content.as_str());
                    self.tracker.record(&call.name, &call.args_json, error);
                    results.push(Part::ToolResult {
                        id: call.id,
                        content,
                        is_error,
                    });
                }
                Ran::Stopped => {
                    // this step's words are already in the step's own event
                    self.step_text.clear();
                    return Ok(Phase::End(End::Stopped));
                }
            }
        }
        Ok(Phase::Review(results))
    }

    /// `tool.finished`: how a call ended, and what the model is told.
    pub(super) async fn finished(
        &self,
        call: &Call,
        outcome: &str,
        text: &str,
        began: Instant,
    ) -> Result<Ran> {
        self.finished_with(call, outcome, text, None, began).await
    }

    async fn finished_with(
        &self,
        call: &Call,
        outcome: &str,
        text: &str,
        detail: Option<Value>,
        began: Instant,
    ) -> Result<Ran> {
        // every result passes the secret filter here, whatever tool made it (FR-sec-11)
        let db = self.agent.db();
        let (text, detail) = self.agent.toolbox().redact(db, text, detail).await;
        let text = clip(&text);
        let mut body = json!({
            "id": call.id,
            "name": call.name,
            "outcome": outcome,
            "text": text,
            "duration_ms": ms(began),
        });
        if let Some(d) = detail {
            body["detail"] = d;
        }
        self.emit_step("tool.finished", body).await?;
        Ok(match outcome {
            "stopped" => Ran::Stopped,
            other => Ran::Result(text, other != "done"),
        })
    }

    pub(super) async fn run_one(&mut self, call: &Call) -> Result<Ran> {
        let began = Instant::now();
        let parsed = serde_json::from_str::<Value>(&call.args_json);
        let args = parsed.as_ref().cloned().unwrap_or(Value::Null);
        let shown = parsed.unwrap_or_else(|_| json!(call.args_json));
        let tool = self.tools.iter().find(|t| t.name() == call.name).cloned();
        let mut body = json!({ "id": call.id, "name": call.name, "args": shown });
        if let Some(kind) = tool.as_ref().and_then(|t| t.kind()) {
            body["kind"] = json!(kind);
        }
        self.emit_step("tool.call", body).await?;
        let Some(tool) = tool else {
            let text = crate::words::no_such_tool(&call.name);
            return self.finished(call, "failed", &text, began).await;
        };
        if args.is_null() {
            let text = crate::words::BAD_JSON;
            return self.finished(call, "failed", text, began).await;
        }
        let ask = GateCall {
            bot_id: self.who,
            thread_id: self.thread.id,
            turn_id: self.id,
            step: self.step,
            call_id: call.id.clone(),
            tool: call.name.clone(),
            category: tool.category().map(str::to_owned),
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
        let permit = match verdict {
            None => {
                return self
                    .finished(call, "stopped", crate::words::STOPPED, began)
                    .await;
            }
            Some(Verdict::Deny(why)) => {
                let text = crate::words::denied(&why);
                return self.finished(call, "denied", &text, began).await;
            }
            Some(Verdict::Allow(p)) => p,
        };
        self.emit_step("tool.started", json!({ "id": call.id }))
            .await?;
        let ctx = ToolContext {
            db: self.agent.db().clone(),
            bot_id: self.who,
            thread_id: self.thread.id,
            turn_id: self.id,
            step: self.step,
            call_id: call.id.clone(),
            stop: self.stop.clone(),
            permit,
        };
        let out = tokio::select! {
            biased;
            _ = stop.wait_for(|v| *v) => None,
            o = tool.run(args, ctx) => Some(o),
        };
        match out {
            None => {
                self.finished(call, "stopped", crate::words::STOPPED, began)
                    .await
            }
            Some(o) => {
                let outcome = if o.is_error { "failed" } else { "done" };
                self.finished_with(call, outcome, &o.text, o.detail, began)
                    .await
            }
        }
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
            db.append(thread_event(self.thread, "interject.promoted", promoted))
                .await?;
            let mut body = json!({ "text": q.text, "from_queue": q.seq });
            if !q.attachments.is_empty() {
                body["attachments"] = json!(q.attachments);
            }
            let e: NewEvent = thread_event(self.thread, "chat.user", body);
            db.append(e).await?;
            said.push(q.text);
        }
        Ok(said)
    }
}
