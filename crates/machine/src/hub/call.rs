//! Running a tool on a hand: sign the call, send it, collect the pieces of the answer (FR-mach-8, FR-mach-14).

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anybot_tools::{ToolContext, ToolOutput};
use serde_json::Value;

use super::{Hub, Live, lock, now_ms};
use crate::{Msg, sign, words};

/// How long a hand gets to answer a call that was cancelled.
const CANCEL_WAIT: Duration = Duration::from_secs(5);

static CALLS: AtomicU64 = AtomicU64::new(0);

impl Hub {
    /// The connected hand `id` if it has sent a beat lately, else the sentence that says it is offline (FR-mach-14).
    async fn alive(&self, id: i64) -> Result<Arc<Live>, String> {
        let live = lock(&self.inner.live).get(&id).cloned();
        match live.filter(|_| self.is_online(id)) {
            Some(l) => Ok(l),
            None => {
                let m = self.inner.db.get_machine(id).await.ok().flatten();
                let name = m
                    .as_ref()
                    .map_or_else(|| id.to_string(), |m| m.name.clone());
                let minutes = m
                    .and_then(|m| m.last_seen_ms)
                    .map(|t| ((now_ms() - t) / 60_000).max(0));
                Err(words::offline(&name, minutes))
            }
        }
    }

    /// Run `tool` with `args` on the hand `id` and wait for what it says. The
    /// gate's permit in `ctx` is checked first and replaced by one signed for
    /// that hand's session; a hand that is offline answers at once and the
    /// call is not kept for later.
    pub async fn call(&self, id: i64, tool: &str, args: Value, mut ctx: ToolContext) -> ToolOutput {
        let live = match self.alive(id).await {
            Ok(l) => l,
            Err(why) => return ToolOutput::error(why),
        };
        if let Err(why) = self.inner.check.verify(tool, &args, &ctx) {
            return ToolOutput::error(words::refused(&why));
        }
        let call = format!("{}-{}", ctx.call_id, CALLS.fetch_add(1, Ordering::Relaxed));
        let permit = sign(&live.key, ctx.bot_id, &ctx.call_id, tool, &args, now_ms());
        let mut rx = live.calls.open(&call);
        let msg = Msg::Call {
            id: call.clone(),
            tool: tool.to_owned(),
            args,
            permit,
            bot_id: ctx.bot_id,
            thread_id: ctx.thread_id,
            turn_id: ctx.turn_id,
            step: ctx.step,
            call_id: ctx.call_id.clone(),
            fill: None,
        };
        if live.out.send(msg).await.is_err() {
            live.calls.close(&call);
            return ToolOutput::error(words::lost(&live.name));
        }
        let mut pieces: Vec<String> = Vec::new();
        let mut cancelled = false;
        let out = loop {
            let next = if cancelled {
                match tokio::time::timeout(CANCEL_WAIT, rx.recv()).await {
                    Ok(m) => m,
                    Err(_) => break ToolOutput::error(words::STOPPED),
                }
            } else {
                tokio::select! {
                    m = rx.recv() => m,
                    () = ctx.cancelled() => {
                        let _ = live.out.send(Msg::Cancel { id: call.clone() }).await;
                        cancelled = true;
                        continue;
                    }
                }
            };
            match next {
                Some(Msg::Progress { text, .. }) => ctx.progress(&text).await,
                Some(Msg::Chunk { text, .. }) => pieces.push(text),
                Some(Msg::Done {
                    is_error, detail, ..
                }) => {
                    break ToolOutput {
                        text: pieces.concat(),
                        is_error,
                        detail,
                    };
                }
                Some(_) => {}
                None => break ToolOutput::error(words::lost(&live.name)),
            }
        };
        live.calls.close(&call);
        out
    }
}

#[cfg(test)]
mod tests {
    use anybot_tools::test_support::{AcceptAll, setup};

    use super::*;
    use crate::Timing;

    // FR-mach-14
    #[tokio::test]
    async fn a_machine_that_never_connected_is_offline_and_the_call_is_not_kept() {
        let s = setup("machine-offline", 0).await;
        let id =
            s.db.add_machine(
                "nas".into(),
                "h".into(),
                String::new(),
                "{}".into(),
                "1".into(),
            )
            .await
            .unwrap();
        let hub = Hub::new(s.db.clone(), Arc::new(AcceptAll), Timing::default());
        let (ctx, _stop) = s.ctx("c1");
        let out = hub.call(id, "shell", serde_json::json!({}), ctx).await;
        assert!(out.is_error && out.text.contains("nas"), "{}", out.text);
        assert!(!hub.is_online(id));
        assert!(hub.online().is_empty());
    }
}
