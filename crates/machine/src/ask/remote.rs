//! The hand's stand-ins for the host's gate, vault and send check: each one asks the host.

use anybot_tools::{
    BoxFuture, FillInfo, Fills, Gate, GateCall, Permit, PostCheck, ToolContext, Verdict,
};
use serde_json::{Value, json};

use super::{Asker, CHECK, GATE, REVEAL, SECRET_INFO};

/// The gate of a hand is the host's.
#[derive(Debug, Clone)]
pub struct RemoteGate {
    asker: Asker,
}

impl RemoteGate {
    /// A gate that asks through `asker`.
    pub fn new(asker: Asker) -> Self {
        Self { asker }
    }
}

impl Gate for RemoteGate {
    fn check<'a>(&'a self, call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async move {
            let body = json!({ "tool": call.tool, "category": call.category, "args": call.args });
            let mut stop = call.stop.clone();
            let stopped = async {
                if stop.wait_for(|v| *v).await.is_err() {
                    std::future::pending::<()>().await;
                }
            };
            let answer = tokio::select! {
                a = self.asker.ask(&call.call_id, GATE, body) => a,
                () = stopped => Err(crate::words::STOPPED.to_owned()),
            };
            match answer {
                Ok(a) if a["allow"].as_bool() == Some(true) => {
                    Verdict::Allow(Permit::signed(String::new()))
                }
                Ok(a) => Verdict::Deny(a["reason"].as_str().unwrap_or_default().to_owned()),
                Err(why) => Verdict::Deny(why),
            }
        })
    }
}

/// Secrets come from the host, one field at a time.
#[derive(Debug, Clone)]
pub struct RemoteFills {
    asker: Asker,
}

impl RemoteFills {
    /// Fills that ask through `asker`.
    pub fn new(asker: Asker) -> Self {
        Self { asker }
    }
}

/// The text of an answer that says `error`.
fn failure(answer: &Value) -> Option<String> {
    answer["error"].as_str().map(str::to_owned)
}

impl Fills for RemoteFills {
    fn info<'a>(
        &'a self,
        ctx: &'a ToolContext,
        id: i64,
    ) -> BoxFuture<'a, Result<Option<FillInfo>, String>> {
        Box::pin(async move {
            let a = self
                .asker
                .ask(&ctx.call_id, SECRET_INFO, json!({ "secret": id }))
                .await?;
            if let Some(why) = failure(&a) {
                return Err(why);
            }
            if a["found"].as_bool() != Some(true) {
                return Ok(None);
            }
            let text = |k: &str| a[k].as_str().unwrap_or_default().to_owned();
            Ok(Some(FillInfo {
                name: text("name"),
                kind: text("kind"),
                sites: a["sites"]
                    .as_array()
                    .map(|s| {
                        s.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default(),
            }))
        })
    }

    fn reveal<'a>(
        &'a self,
        ctx: &'a ToolContext,
        id: i64,
        field: &'a str,
        purpose: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>> {
        Box::pin(async move {
            let body = json!({ "secret": id, "field": field, "purpose": purpose });
            let a = self.asker.ask(&ctx.call_id, REVEAL, body).await?;
            match failure(&a) {
                Some(why) => Err(why),
                None => Ok(a["value"].as_str().map(str::to_owned)),
            }
        })
    }
}

/// The words about to be sent are read by the host's check (FR-br-19): the
/// model that reads them, and the Bot's setting for it, are the host's.
#[derive(Debug, Clone)]
pub struct RemotePostCheck {
    asker: Asker,
}

impl RemotePostCheck {
    /// A check that asks through `asker`.
    pub fn new(asker: Asker) -> Self {
        Self { asker }
    }
}

impl PostCheck for RemotePostCheck {
    fn check<'a>(
        &'a self,
        ctx: &'a ToolContext,
        text: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>> {
        Box::pin(async move {
            let a = self
                .asker
                .ask(&ctx.call_id, CHECK, json!({ "text": text }))
                .await?;
            if let Some(why) = failure(&a) {
                return Err(why);
            }
            Ok(a["refused"].as_str().map(str::to_owned))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call() -> GateCall {
        GateCall {
            bot_id: 1,
            thread_id: 1,
            turn_id: 1,
            step: 1,
            call_id: "c1~nav1".into(),
            tool: "browser".into(),
            category: None,
            args: json!({}),
            stop: tokio::sync::watch::channel(false).1,
        }
    }

    #[tokio::test]
    async fn without_a_session_the_gate_of_a_hand_denies_and_the_check_cannot_be_asked() {
        let asker = Asker::default();
        let gate = RemoteGate::new(asker.clone());
        assert!(matches!(gate.check(&call()).await, Verdict::Deny(_)));
        let ctx = anybot_tools::test_support::setup("machine-remote-check", 0).await;
        let (ctx, _stop) = ctx.ctx("c1");
        assert!(
            RemotePostCheck::new(asker)
                .check(&ctx, "words")
                .await
                .is_err()
        );
    }
}
