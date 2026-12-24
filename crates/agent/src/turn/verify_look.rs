//! One look the check of a goal asks for, run quietly (through the gate and the secret filter, but not written
//! into the chat or counted as the worker's).

use anybot_provider::Part;
use anybot_tools::{GateCall, Verdict, clip};

use super::{Call, Turn};
use crate::error::Result;

/// What one look came to: the text, whether it failed, and the picture it took.
pub(super) type Looked = (String, bool, Option<Part>);

impl Turn<'_> {
    /// Run a call the check asked for, if it only looks; `sees` says whether its picture is given back.
    pub(super) async fn look(&self, call: &Call, sees: bool) -> Result<Looked> {
        let failed = |t: String| Ok((t, true, None));
        let tool = self
            .tools
            .iter()
            .find(|t| t.name() == call.name && anybot_core::can_look(t.name()))
            .cloned();
        let Some(tool) = tool else {
            return failed(crate::words::no_such_tool(&call.name));
        };
        let (mut args, refusal) = super::args::read(&call.args_json, &tool.schema());
        if let Some(text) = refusal {
            return failed(text);
        }
        if !anybot_core::only_looks(&call.name, &args) {
            return failed(crate::verify_words::ONLY_LOOK.to_owned());
        }
        if let Err(t) = self.place(&call.name, &mut args).await {
            return failed(t);
        }
        let ask = GateCall {
            bot_id: self.who,
            thread_id: self.thread.id,
            turn_id: self.id,
            step: self.step,
            call_id: format!("verify-{}", call.id),
            tool: call.name.clone(),
            category: tool.category().map(str::to_owned),
            args: args.clone(),
            stop: self.stop.clone(),
        };
        let permit = match self.agent.toolbox().gate().check(&ask).await {
            Verdict::Allow(p) => p,
            Verdict::Deny(why) => return failed(crate::words::denied(&why)),
        };
        let Some(out) = self.invoke(call, &tool, args, permit).await else {
            return failed(crate::words::STOPPED.to_owned());
        };
        let db = self.agent.db();
        let (text, detail) = self.agent.toolbox().redact(db, &out.text, out.detail).await;
        let picture = if sees {
            self.picture_of(detail.as_ref(), &text).await?
        } else {
            None
        };
        Ok((clip(&text), out.is_error, picture))
    }
}
