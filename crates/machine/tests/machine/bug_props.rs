//! Property tests for the fixed hand-asks-host bugs (#689).

use std::sync::Arc;

use anybot_tools::{BoxFuture, PostCheck, ToolContext, ToolOutput};
use proptest::prelude::*;
use serde_json::{Value, json};

use super::support::{Fake, connected_asking};
use anybot_machine::Timing;

/// A check that keeps back words with `bad` in them and cannot tell for `unsure`.
struct Reader;

impl PostCheck for Reader {
    fn check<'a>(
        &'a self,
        ctx: &'a ToolContext,
        text: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>> {
        Box::pin(async move {
            // the host reads it for the call that sends, not for what the hand says
            assert_eq!(ctx.call_id, "send1");
            if text.contains("bad") {
                Ok(Some("no bad words".to_owned()))
            } else if text.contains("unsure") {
                Err("no answer".to_owned())
            } else {
                Ok(None)
            }
        })
    }
}

// bug: 0019380c
#[test]
fn whatever_a_hand_is_about_to_send_the_hosts_check_reads_it_and_its_verdict_decides() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let c = rt.block_on(async {
        let send = |check: Arc<anybot_machine::RemotePostCheck>| {
            Fake::tool("browser", move |args: Value, ctx: ToolContext| {
                let check = check.clone();
                Box::pin(async move {
                    let text = args["text"].as_str().unwrap_or_default().to_owned();
                    match PostCheck::check(check.as_ref(), &ctx, &text).await {
                        Ok(None) => ToolOutput::ok("sent"),
                        Ok(Some(why)) => ToolOutput::error(format!("kept back: {why}")),
                        Err(why) => ToolOutput::error(format!("could not check: {why}")),
                    }
                })
            })
        };
        let c = connected_asking(
            "ask-check-prop",
            Timing::default(),
            None,
            |permit, asker, _| {
                let tool = send(Arc::new(anybot_machine::RemotePostCheck::new(asker)));
                anybot_tools::guarded(vec![tool], &permit)
            },
        )
        .await;
        c.rig.hub.set_post_check(Arc::new(Reader));
        c
    });
    proptest!(ProptestConfig::with_cases(20), |(pre in "[a-z ]{0,8}", word in prop_oneof![Just(""), Just("bad"), Just("unsure")], post in "[a-z ]{0,8}")| {
        let text = format!("{pre}{word}{post}");
        let got = rt.block_on(async {
            let (ctx, _stop) = c.ctx("send1");
            c.rig.hub.call(c.machine, "browser", json!({ "text": text }), ctx).await
        });
        let want = if text.contains("bad") {
            ToolOutput::error("kept back: no bad words")
        } else if text.contains("unsure") {
            ToolOutput::error("could not check: no answer")
        } else {
            ToolOutput::ok("sent")
        };
        prop_assert_eq!(got, want);
    });
}
