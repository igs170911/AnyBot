//! A tool on a hand asking the host's permission gate about what it is about to do (FR-scr-10): the screen tool knows which program and which button only when it has looked.

use std::sync::Arc;

use anybot_store::machine_ref;
use anybot_tools::{Gate, GateCall, ToolContext, Verdict};
use serde_json::Value;

use super::{Hub, Live, lock};
use crate::Msg;

impl Hub {
    /// Use `gate` for what the tools on hands ask about.
    pub fn set_gate(&self, gate: Arc<dyn Gate>) {
        *lock(&self.inner.gate) = Some(gate);
    }

    /// Judge `args` as the call `call` of a tool on `live`, on the machine that runs it, and answer the hand when the gate has decided (it may wait for the user).
    pub(super) fn ask_gate(
        &self,
        live: &Live,
        call: &str,
        n: u64,
        mut args: Value,
        ctx: &ToolContext,
    ) {
        if let Some(map) = args.as_object_mut() {
            map.insert("machine".into(), Value::String(machine_ref(live.id)));
        }
        let gate = lock(&self.inner.gate).clone();
        let asked = GateCall {
            bot_id: ctx.bot_id,
            thread_id: ctx.thread_id,
            turn_id: ctx.turn_id,
            step: ctx.step,
            call_id: format!("{}~hand{n}", ctx.call_id),
            tool: "computer".to_owned(),
            category: Some("screen".to_owned()),
            args,
            stop: ctx.stop.clone(),
        };
        let (out, id) = (live.out.clone(), call.to_owned());
        tokio::spawn(async move {
            let (allow, why) = match gate {
                Some(g) => match g.check(&asked).await {
                    Verdict::Allow(_) => (true, String::new()),
                    Verdict::Deny(why) => (false, why),
                },
                None => (false, crate::words::no_gate()),
            };
            let _ = out.send(Msg::Answer { id, n, allow, why }).await;
        });
    }
}
