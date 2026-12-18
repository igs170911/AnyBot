//! A tool call started while the model is still writing it (INV-early-2, INV-early-3, INV-early-4).
//!
//! When the first call of a step names a tool that takes the items of an array one by one (`Tool::items_field`) and
//! its first item is written with a second one coming, the call goes through the gate and the tool starts; every
//! item the model finishes is handed over (`ToolContext::more`) and done at once. What the tool did is kept in memory
//! until the step is written (`tool.finished` is never before the `step.model` that names it) and is the call's result
//! when the call comes complete.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use anybot_tools::{
    Follow, GateCall, ItemScan, ItemSender, ToolContext, ToolOutput, Verdict, items_channel,
};
use serde_json::{Map, Value, json};
use tokio::task::JoinHandle;

use super::exec::Ran;
use super::{Call, Turn};
use crate::error::Result;

/// How much of a call is read to find out whether its tool takes its items one by one.
const PROBE_LIMIT: usize = 4096;

/// How long a stopped call may take to end its step on its own before it is cut.
const STOP_WAIT: Duration = Duration::from_secs(15);

/// A call that was started before it was complete.
pub(super) struct Running {
    id: String,
    name: String,
    send: Option<ItemSender>,
    handle: Option<JoinHandle<ToolOutput>>,
    began: Instant,
    /// The call as the model wrote it in the end, once it is.
    full: Option<String>,
    /// What was written in the end is not what was done.
    mismatch: bool,
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(h) = &self.handle {
            h.abort();
        }
    }
}

/// What the turn knows about starting the first call of the step early.
#[derive(Default)]
pub(super) struct Early {
    /// The first call of the attempt: only it is started early.
    first: Option<String>,
    /// Not for this attempt: not the kind of call, or it could not be started.
    off: bool,
    /// Reads the head of the call until the tool says which array it takes by items.
    probe: Option<ItemScan>,
    scan: Option<ItemScan>,
    field: &'static str,
    text: String,
    /// The items handed over (or to hand over), in the order written.
    sent: Vec<Value>,
    run: Mutex<Option<Running>>,
}

impl Early {
    /// The call as far as it is written: the members before the array and the items done.
    fn partial(&self) -> Value {
        let mut m = self
            .scan
            .as_ref()
            .map_or_else(Map::new, |s| s.head().clone());
        m.insert(self.field.to_owned(), Value::Array(self.sent.clone()));
        Value::Object(m)
    }

    /// Whether the call written in the end (`text`) is what was done: the same members, the same items.
    fn consistent(&self, text: &str) -> bool {
        let Ok(Value::Object(mut full)) = serde_json::from_str::<Value>(text) else {
            return false;
        };
        let items = full.remove(self.field);
        let head = self.scan.as_ref().map(|s| s.head().clone());
        items == Some(Value::Array(self.sent.clone())) && head == Some(full)
    }

    /// Start over for the next attempt (what is running stays with the step until it is taken).
    pub(super) fn reset(&mut self) {
        let run = std::mem::take(&mut self.run);
        *self = Self::default();
        self.run = run;
    }

    fn running_id(&self) -> Option<String> {
        crate::agent::lock(&self.run).as_ref().map(|r| r.id.clone())
    }
}

impl Turn<'_> {
    /// A piece of the arguments of the call `id` (`name`) the model is writing.
    pub(super) async fn early_delta(&mut self, id: &str, name: &str, delta: &str) -> Result<()> {
        if self.early.off {
            return Ok(());
        }
        match self.early.first.as_deref() {
            None => self.early.first = Some(id.to_owned()),
            Some(first) if first != id => return Ok(()),
            Some(_) => {}
        }
        self.early.text.push_str(delta);
        let Some(fresh) = self.early_read(name, delta) else {
            return Ok(());
        };
        if self.early.running_id().as_deref() == Some(id) {
            self.early_hand_over(fresh);
            return Ok(());
        }
        let ready = self.early.scan.as_ref().is_some_and(|s| {
            !s.failed() && !self.early.sent.is_empty() && s.after_first() == Follow::Comma
        });
        if ready && !self.early_start(id, name).await? {
            self.early.off = true;
        }
        Ok(())
    }

    /// Read `delta`: the items it completed, once it is known which array to read.
    fn early_read(&mut self, name: &str, delta: &str) -> Option<Vec<Value>> {
        if let Some(scan) = self.early.scan.as_mut() {
            let items = scan.push(delta);
            self.early.sent.extend(items.iter().cloned());
            return Some(items);
        }
        let probe = self
            .early
            .probe
            .get_or_insert_with(|| ItemScan::new("\u{0}"));
        probe.push(delta);
        if probe.failed() || self.early.text.len() > PROBE_LIMIT {
            self.early.off = true;
            return None;
        }
        let tool = self.tools.iter().find(|t| t.name() == name)?;
        let field = tool.items_field(&Value::Object(probe.head().clone()))?;
        let mut scan = ItemScan::new(field);
        self.early.sent = scan.push(&self.early.text);
        self.early.scan = Some(scan);
        self.early.field = field;
        self.early.probe = None;
        Some(self.early.sent.clone())
    }

    /// Give the running tool the items that were just finished; no more of them once the array is read to its end or
    /// is not what it should be.
    fn early_hand_over(&mut self, items: Vec<Value>) {
        let over = self
            .early
            .scan
            .as_ref()
            .is_none_or(|s| s.failed() || s.closed());
        if let Some(run) = crate::agent::lock(&self.early.run).as_mut() {
            if let Some(tx) = &run.send {
                for item in items {
                    tx.send(item);
                }
            }
            if over {
                run.send = None;
            }
        }
    }

    /// Start the call: the gate looks at what is written so far, the events say it began, the tool runs. `false` when
    /// it is not to be started early (the call then runs the usual way when it is complete).
    async fn early_start(&mut self, id: &str, name: &str) -> Result<bool> {
        let Some(tool) = self.tools.iter().find(|t| t.name() == name).cloned() else {
            return Ok(false);
        };
        let head = self.early.partial();
        let schema = tool.schema();
        let mut args = Value::Object(
            self.early
                .scan
                .as_ref()
                .map(|s| s.head().clone())
                .unwrap_or_default(),
        );
        if super::args::read(&args.to_string(), &schema).1.is_some()
            || self.machine_may_follow(name, &args).await?
            || self.place(name, &mut args).await.is_err()
            || super::place::hand_of(&args).is_some()
            || self.plan_refusal(name, &args).is_some()
            || self.notes_refusal(name, &args).await?.is_some()
            || self.tracker.may_repeat(name, &head)
            || self.unresolved_may_repeat(tool.kind(), name, &head).await?
        {
            return Ok(false);
        }
        let ask = GateCall {
            bot_id: self.who,
            thread_id: self.thread.id,
            turn_id: self.id,
            step: self.step,
            call_id: id.to_owned(),
            tool: name.to_owned(),
            category: anybot_tools::gate_category(&*tool),
            args: args.clone(),
            stop: self.stop.clone(),
        };
        let gate = self.agent.toolbox().gate().clone();
        // a call that would put a card up waits for the whole call, as it always did: nothing here waits for a person
        if !gate.would_allow(&ask).await {
            return Ok(false);
        }
        let mut stop = self.stop.clone();
        let verdict = tokio::select! {
            biased;
            _ = stop.wait_for(|v| *v) => return Ok(false),
            v = gate.check(&ask) => v,
        };
        let Verdict::Allow(permit) = verdict else {
            return Ok(false);
        };
        let mut shown = json!({ "id": id, "name": name, "args": head, "partial": true });
        if let Some(kind) = tool.kind() {
            shown["kind"] = json!(kind);
        }
        shown["step"] = self.plan_step(id, name, &args).await?;
        self.emit_step("tool.call", shown).await?;
        self.emit_step("tool.started", json!({ "id": id })).await?;
        self.early_spawn(id, name, tool, args, permit).await;
        Ok(true)
    }

    /// Run the tool with the items written so far and the ones still to come.
    async fn early_spawn(
        &self,
        id: &str,
        name: &str,
        tool: std::sync::Arc<dyn anybot_tools::Tool>,
        args: Value,
        permit: anybot_tools::Permit,
    ) {
        let (send, items) = items_channel();
        for item in &self.early.sent {
            send.send(item.clone());
        }
        let ctx = ToolContext {
            db: self.agent.db().clone(),
            bot_id: self.who,
            thread_id: self.thread.id,
            turn_id: self.id,
            step: self.step,
            call_id: id.to_owned(),
            stop: self.stop.clone(),
            permit,
            sees: self.sees().await,
            more: Some(items),
        };
        let handle = tokio::spawn(async move { tool.run(args, ctx).await });
        *crate::agent::lock(&self.early.run) = Some(Running {
            id: id.to_owned(),
            name: name.to_owned(),
            send: Some(send),
            handle: Some(handle),
            began: Instant::now(),
            full: None,
            mismatch: false,
        });
    }

    /// Whether the machine the call is for may still be written after the steps: the tool can go to another machine,
    /// this Bot has one, and the part written so far does not say which. Then the steps could be done on the wrong one.
    async fn machine_may_follow(&self, name: &str, head: &Value) -> Result<bool> {
        if !self.agent.toolbox().machines().remote(name) {
            return Ok(false);
        }
        let named = head["machine"]
            .as_str()
            .is_some_and(|m| !m.trim().is_empty());
        if named {
            return Ok(false);
        }
        let all = self.agent.db().list_machines().await?;
        Ok(all.iter().any(|m| !m.is_host))
    }

    /// The call `id` is complete: no more items come, and what was done is compared with what was written.
    pub(super) fn early_complete(&mut self, id: &str, args_json: &str) {
        if self.early.first.as_deref() != Some(id) {
            return;
        }
        let ok = self.early.consistent(args_json);
        let mut slot = crate::agent::lock(&self.early.run);
        match slot.as_mut() {
            Some(run) if run.id == id => {
                run.send = None;
                run.mismatch = !ok;
                run.full = Some(args_json.to_owned());
            }
            _ => self.early.off = true,
        }
    }

    /// The call the model wrote only in part, as the call it became: the members and the items that were done.
    fn early_unfinished_call(&self, run: &Running) -> Call {
        Call {
            id: run.id.clone(),
            name: run.name.clone(),
            args_json: self.early.partial().to_string(),
        }
    }

    /// The model's call is over. A call started early whose end never came (the model was cut at the output limit, the
    /// user pressed stop, the connection broke) gets the step it was written in, and what it did is its result.
    pub(super) async fn early_end(&mut self, finished: bool) -> Result<()> {
        let taken = {
            let mut slot = crate::agent::lock(&self.early.run);
            match slot.as_ref() {
                Some(r) if r.full.is_none() => slot.take(),
                _ => None,
            }
        };
        let Some(mut run) = taken else {
            return Ok(());
        };
        let call = self.early_unfinished_call(&run);
        run.send = None;
        if finished {
            // the model came to an end without writing the rest: the call is what was done, and the step goes on
            run.mismatch = true;
            run.full = Some(call.args_json.clone());
            self.step_calls.insert(0, call);
            *crate::agent::lock(&self.early.run) = Some(run);
            return Ok(());
        }
        let out = self.early_result(&mut run).await;
        self.step_calls.push(call.clone());
        self.record_step().await?;
        // the step's words are in the step's own event
        self.step_text.clear();
        let outcome = if *self.stop.borrow() {
            "stopped"
        } else if out.is_error {
            "failed"
        } else {
            "done"
        };
        self.finished_ran(&call, outcome, &out.text, out.detail, run.began)
            .await?;
        Ok(())
    }

    /// The call `id` was started early: it is taken for the step's run.
    pub(super) fn early_take(&self, id: &str) -> Option<Running> {
        let mut slot = crate::agent::lock(&self.early.run);
        match slot.as_ref() {
            Some(r) if r.id == id => slot.take(),
            _ => None,
        }
    }

    /// What the tool did, once its items are over; cut after a while when the user pressed stop and it does not end.
    async fn early_result(&self, run: &mut Running) -> ToolOutput {
        run.send = None;
        let Some(mut handle) = run.handle.take() else {
            return ToolOutput::error(crate::words::EARLY_BROKE);
        };
        let mut stop = self.stop.clone();
        let joined = tokio::select! {
            biased;
            r = &mut handle => r,
            () = async {
                let _ = stop.wait_for(|v| *v).await;
                tokio::time::sleep(STOP_WAIT).await;
            } => {
                handle.abort();
                return ToolOutput::error(crate::words::STOPPED);
            }
        };
        joined.unwrap_or_else(|_| ToolOutput::error(crate::words::EARLY_BROKE))
    }

    /// The result of a call that was started early, written as the call's `tool.finished`.
    pub(super) async fn early_finish(&self, call: &Call, mut run: Running) -> Result<Ran> {
        let mut out = self.early_result(&mut run).await;
        if run.mismatch {
            out.text = format!("{}\n{}", out.text, crate::words::EARLY_MISMATCH);
            out.is_error = true;
        }
        let outcome = if *self.stop.borrow() {
            "stopped"
        } else if out.is_error {
            "failed"
        } else {
            "done"
        };
        self.finished_ran(call, outcome, &out.text, out.detail, run.began)
            .await
    }

    /// A call started early that no step ran (the user pressed stop in between): it ends as stopped.
    pub(super) async fn early_leftover(&self) -> Result<()> {
        let left = crate::agent::lock(&self.early.run).take();
        let Some(run) = left else {
            return Ok(());
        };
        let call = Call {
            id: run.id.clone(),
            name: run.name.clone(),
            args_json: run.full.clone().unwrap_or_default(),
        };
        self.early_finish(&call, run).await?;
        Ok(())
    }
}

#[cfg(test)]
mod more_tests;
#[cfg(test)]
pub(super) mod tests;
