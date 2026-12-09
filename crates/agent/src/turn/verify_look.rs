//! The check's own calls: one model call that may ask for tools, and one look the check asks for, run quietly
//! (through the gate and the secret filter, but not written into the chat or counted as the worker's).

use std::sync::Arc;

use anybot_provider::{Event, Part, ProviderError, Request};
use anybot_tools::{GateCall, Verdict, clip};

use super::{Call, Turn};
use crate::Gateway;
use crate::error::Result;

/// The words and the tool calls of one answer.
pub(super) async fn ask_with_tools(
    gateway: &Arc<dyn Gateway>,
    provider_id: i64,
    req: Request,
) -> std::result::Result<(String, Vec<Call>), ProviderError> {
    let mut rx = gateway.chat(provider_id, req).await?;
    let (mut text, mut calls) = (String::new(), Vec::new());
    while let Some(e) = rx.recv().await {
        match e {
            Event::TextDelta { text: t } => text.push_str(&t),
            Event::ToolCall {
                id,
                name,
                args_json,
            } => calls.push(Call {
                id,
                name,
                args_json,
            }),
            Event::Error { kind, message } => return Err(ProviderError { kind, message }),
            Event::Done { .. } => break,
            _ => {}
        }
    }
    Ok((text, calls))
}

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
        let (mut args, _) = super::args::parse(&call.args_json, &tool.schema()).unwrap_or_default();
        if args.is_null() {
            return failed(crate::words::BAD_JSON.to_owned());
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use anybot_provider::{ErrorKind, Request};
    use serde_json::json;

    use super::ask_with_tools;
    use crate::Gateway;
    use crate::test_support::scripted::{Reply, Scripted};

    #[tokio::test]
    async fn one_answer_gives_its_words_and_its_calls_or_the_error() {
        let gw: Arc<dyn Gateway> = Scripted::new(|_: &Request| {
            Reply::calls(&[("v1", "read_file", json!({ "path": "a" }))]).with_text("看一下")
        });
        let (text, calls) = ask_with_tools(&gw, 1, Request::ask("m", "x"))
            .await
            .unwrap();
        assert_eq!(text, "看一下");
        assert_eq!(
            (calls[0].id.as_str(), calls[0].name.as_str()),
            ("v1", "read_file")
        );
        let gw: Arc<dyn Gateway> = Scripted::new(|_: &Request| Reply::fail(ErrorKind::Temporary));
        let err = ask_with_tools(&gw, 1, Request::ask("m", "x"))
            .await
            .unwrap_err();
        assert_eq!(err.kind, ErrorKind::Temporary);
    }
}
