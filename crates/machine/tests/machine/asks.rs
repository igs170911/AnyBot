//! A tool on the hand asks the host: the gate decides (FR-mach-23), a secret goes over once (FR-sec-18).

use std::sync::{Arc, Mutex};

use anybot_machine::{RemoteFills, RemoteGate, Timing};
use anybot_tools::{
    BoxFuture, FillInfo, Fills, Gate, GateCall, Permit, Tool, ToolContext, ToolOutput, Verdict,
};
use serde_json::{Value, json};

use super::support::{Connected, Fake, connected_asking};

/// A gate that says yes to pages of `ok.test` and writes down what it was asked.
struct Judge {
    seen: Mutex<Vec<GateCall>>,
}

impl Gate for Judge {
    fn check<'a>(&'a self, call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async move {
            self.seen.lock().map(|mut s| s.push(call.clone())).ok();
            if call.args.to_string().contains("ok.test")
                || call.category.as_deref() == Some("secret")
            {
                Verdict::Allow(Permit::unchecked())
            } else {
                Verdict::Deny("not this one".to_owned())
            }
        })
    }
}

/// One secret, and a count of how often it was handed over.
struct Safe {
    given: Mutex<u32>,
}

impl Fills for Safe {
    fn info<'a>(
        &'a self,
        _ctx: &'a ToolContext,
        id: i64,
    ) -> BoxFuture<'a, Result<Option<FillInfo>, String>> {
        Box::pin(async move {
            Ok((id == 7).then(|| FillInfo {
                name: "mail".into(),
                kind: "login".into(),
                sites: vec!["ok.test".into()],
            }))
        })
    }

    fn reveal<'a>(
        &'a self,
        _ctx: &'a ToolContext,
        _id: i64,
        field: &'a str,
        _purpose: &'a str,
    ) -> BoxFuture<'a, Result<Option<String>, String>> {
        Box::pin(async move {
            self.given.lock().map(|mut g| *g += 1).ok();
            Ok(Some(format!("value-of-{field}")))
        })
    }
}

/// A tool that does what the browser (or the screen tool) does: ask the gate, then (when told) fill a secret twice.
fn page_tool(name: &'static str, gate: RemoteGate, fills: RemoteFills) -> Arc<dyn Tool> {
    Fake::tool(name, move |args: Value, ctx: ToolContext| {
        let (gate, fills) = (gate.clone(), fills.clone());
        Box::pin(async move {
            let stop = tokio::sync::watch::channel(false).1;
            let mut call = GateCall {
                bot_id: 999,
                thread_id: 999,
                turn_id: 999,
                step: 9,
                call_id: format!("{}~nav1", ctx.call_id),
                tool: name.into(),
                category: None,
                args: json!({ "action": "open", "url": args["url"] }),
                stop,
            };
            if let Verdict::Deny(why) = gate.check(&call).await {
                return ToolOutput::error(format!("denied: {why}"));
            }
            let Some(id) = args["ask"].as_i64().or(args["secret"].as_i64()) else {
                return ToolOutput::ok("opened");
            };
            let Ok(Some(info)) = fills.info(&ctx, id).await else {
                return ToolOutput::error("no such secret");
            };
            call.category = Some("secret".into());
            call.args = json!({ "action": "fill", "secret": id, "url": args["url"] });
            if let Verdict::Deny(why) = gate.check(&call).await {
                return ToolOutput::error(format!("denied: {why}"));
            }
            let first = fills.reveal(&ctx, id, "password", "test").await;
            let second = fills.reveal(&ctx, id, "password", "test").await;
            ToolOutput::ok(format!("{} {first:?} {second:?}", info.name))
        })
    })
}

async fn rig(name: &str) -> (Connected, Arc<Judge>, Arc<Safe>) {
    let judge = Arc::new(Judge {
        seen: Mutex::default(),
    });
    let safe = Arc::new(Safe {
        given: Mutex::new(0),
    });
    let (j, s) = (judge.clone(), safe.clone());
    let c = connected_asking(name, Timing::default(), Some((j, s)), |check, asker, _| {
        let (gate, fills) = (RemoteGate::new(asker.clone()), RemoteFills::new(asker));
        let tools = vec![
            page_tool("browser", gate.clone(), fills.clone()),
            page_tool("computer", gate, fills),
        ];
        anybot_tools::guarded(tools, &check)
    })
    .await;
    (c, judge, safe)
}

async fn call(c: &Connected, args: Value, id: &str) -> ToolOutput {
    let (ctx, _stop) = c.ctx(id);
    c.rig.hub.call(c.machine, "browser", args, ctx).await
}

// FR-mach-23
#[tokio::test]
async fn a_page_the_hand_wants_to_open_is_judged_by_the_hosts_gate_as_that_call() {
    let (c, judge, _) = rig("ask-gate").await;
    let yes = call(&c, json!({ "url": "https://ok.test/a" }), "c1").await;
    assert_eq!(yes, ToolOutput::ok("opened"));
    let no = call(&c, json!({ "url": "https://bad.test/" }), "c2").await;
    assert_eq!(no, ToolOutput::error("denied: not this one"));
    let seen = judge.seen.lock().map(|s| s.clone()).unwrap_or_default();
    assert_eq!(seen.len(), 2);
    // who asks and where it runs is the host's word, not the hand's
    assert_eq!((seen[0].bot_id, seen[0].thread_id), (c.bot, c.thread));
    assert_eq!(seen[0].args["machine"], json!(format!("{}", c.machine)));
    assert_ne!(seen[0].call_id, seen[1].call_id);
}

// FR-sec-18: the screen tool of a hand types a saved password as the browser does
#[tokio::test]
async fn the_screen_tool_of_a_hand_gets_the_secret_it_names_once() {
    let (c, _, safe) = rig("ask-secret-screen").await;
    let (ctx, _stop) = c.ctx("c1");
    let args = json!({ "url": "https://ok.test/", "secret": 7 });
    let out = c.rig.hub.call(c.machine, "computer", args, ctx).await;
    assert!(
        out.text.contains("Some(\"value-of-password\")"),
        "{}",
        out.text
    );
    assert_eq!(safe.given.lock().map(|g| *g).unwrap_or(0), 1);
}

// FR-sec-18
#[tokio::test]
async fn a_secret_goes_to_the_hand_only_the_one_the_call_names_and_only_once() {
    let (c, judge, safe) = rig("ask-secret").await;
    let out = call(&c, json!({ "url": "https://ok.test/", "secret": 7 }), "c1").await;
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text.contains("Some(\"value-of-password\")"),
        "{}",
        out.text
    );
    // the second ask for the same yes is refused
    assert!(out.text.contains("Err("), "{}", out.text);
    assert_eq!(safe.given.lock().map(|g| *g).unwrap_or(0), 1);
    assert!(judge.seen.lock().is_ok_and(|s| s.len() == 2));
}

// FR-sec-18
#[tokio::test]
async fn a_secret_the_call_did_not_name_is_not_even_described() {
    let (c, _, safe) = rig("ask-other").await;
    // the call names no secret, the tool asks for 7 anyway
    let out = call(&c, json!({ "url": "https://ok.test/", "ask": 7 }), "c1").await;
    assert_eq!(out, ToolOutput::error("no such secret"));
    assert_eq!(safe.given.lock().map(|g| *g).unwrap_or(0), 0);
}

/// A check that keeps back words with `bad` in them.
struct Reader;

impl anybot_tools::PostCheck for Reader {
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

// FR-br-19
#[tokio::test]
async fn the_words_a_hand_is_about_to_send_are_read_by_the_hosts_check() {
    let send = |check: Arc<anybot_machine::RemotePostCheck>| {
        Fake::tool("browser", move |args: Value, ctx: ToolContext| {
            let check = check.clone();
            Box::pin(async move {
                let text = args["text"].as_str().unwrap_or_default().to_owned();
                match anybot_tools::PostCheck::check(check.as_ref(), &ctx, &text).await {
                    Ok(None) => ToolOutput::ok("sent"),
                    Ok(Some(why)) => ToolOutput::error(format!("kept back: {why}")),
                    Err(why) => ToolOutput::error(format!("could not check: {why}")),
                }
            })
        })
    };
    let c = connected_asking("ask-check", Timing::default(), None, |permit, asker, _| {
        let tool = send(Arc::new(anybot_machine::RemotePostCheck::new(asker)));
        anybot_tools::guarded(vec![tool], &permit)
    })
    .await;
    c.rig.hub.set_post_check(Arc::new(Reader));
    let go = |text: &str| {
        let (ctx, _stop) = c.ctx("send1");
        let hub = c.rig.hub.clone();
        let (machine, args) = (c.machine, json!({ "text": text }));
        async move { hub.call(machine, "browser", args, ctx).await }
    };
    assert_eq!(go("hello").await, ToolOutput::ok("sent"));
    assert_eq!(
        go("a bad one").await,
        ToolOutput::error("kept back: no bad words")
    );
    assert_eq!(
        go("unsure").await,
        ToolOutput::error("could not check: no answer")
    );
}
