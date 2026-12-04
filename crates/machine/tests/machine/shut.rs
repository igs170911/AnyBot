//! What the host closes to a hand's commands travels with the call (FR-files-6), and a command's output so far comes back as a stream.

use std::sync::{Arc, Mutex};

use anybot_core::SandboxRules;
use anybot_machine::{HandRules, Timing};
use anybot_tools::{BoxFuture, Closed, Tool, ToolContext, ToolOutput};
use serde_json::{Value, json};

use super::support::{Connected, Fake, connected_asking};

/// What the host would say is closed: the same for every Bot, patterns as written.
struct Shut;

impl Closed for Shut {
    fn closed(&self, _bot_id: i64) -> SandboxRules {
        SandboxRules::default()
    }
    fn names(&self, _bot_id: i64) -> Vec<(String, String)> {
        Vec::new()
    }
    fn closed_on(&self, _bot_id: i64, machine: &str) -> SandboxRules {
        SandboxRules {
            deny_read: vec![format!("~/secret-{machine}/**")],
            deny_write: vec!["{workdir}/keep/**".into()],
        }
    }
}

/// A tool that says what its Bot is closed to on this hand, and prints two lines on the way.
fn probe(rules: Arc<HandRules>, seen: Arc<Mutex<Vec<String>>>) -> Arc<dyn Tool> {
    Fake::tool("shell", move |_args: Value, ctx: ToolContext| {
        let (rules, seen) = (rules.clone(), seen.clone());
        let work: BoxFuture<'static, ToolOutput> = Box::pin(async move {
            ctx.progress("first line").await;
            ctx.progress("first line\nsecond line").await;
            // a command that is still running: the lines travel while it does
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            let closed = rules.closed(ctx.bot_id);
            seen.lock()
                .map(|mut s| s.push(json!(closed.deny_read).to_string()))
                .ok();
            ToolOutput::ok(
                json!({"read": closed.deny_read, "write": closed.deny_write}).to_string(),
            )
        });
        work
    })
}

async fn rig(name: &str, seen: Arc<Mutex<Vec<String>>>) -> Connected {
    let c = connected_asking(name, Timing::default(), None, |check, _, rules| {
        anybot_tools::guarded(vec![probe(rules, seen)], &check)
    })
    .await;
    let _ = c.rig.hub.clone().with_closed(Arc::new(Shut));
    c
}

// FR-files-6
#[tokio::test]
async fn the_rules_the_host_closes_reach_the_hand_filled_in_with_its_own_folders() {
    let c = rig("shut-rules", Arc::default()).await;
    let (ctx, _stop) = c.ctx("c1");
    let out = c.rig.hub.call(c.machine, "shell", json!({}), ctx).await;
    assert!(!out.is_error, "{}", out.text);
    let said: Value = serde_json::from_str(&out.text).unwrap_or_default();
    let read = said["read"].as_array().cloned().unwrap_or_default();
    let write = said["write"].as_array().cloned().unwrap_or_default();
    // the hand's own data folder is always closed; the host's rule names this machine
    assert!(read.len() >= 2 && write.len() >= 2, "{said}");
    let home = std::env::home_dir().unwrap_or_default();
    let want = format!("{}/secret-{}/**", home.to_string_lossy(), c.machine);
    assert!(
        read.iter().any(|p| p.as_str() == Some(want.as_str())),
        "{said}"
    );
    assert!(
        write.iter().any(|p| p
            .as_str()
            .is_some_and(|p| p.ends_with("/keep/**") && !p.contains("{workdir}"))),
        "{said}"
    );
}

// FR-mach-8
#[tokio::test]
async fn the_output_so_far_of_a_hand_command_shows_under_the_call_on_the_host() {
    let c = rig("shut-progress", Arc::default()).await;
    let (ctx, _stop) = c.ctx("c1");
    let db = c.rig.db.clone();
    let out = c.rig.hub.call(c.machine, "shell", json!({}), ctx).await;
    assert!(!out.is_error, "{}", out.text);
    let events = db.read_since(0, 500).await.unwrap_or_default();
    let lines: Vec<String> = events
        .iter()
        .filter(|e| e.data.kind == "tool.progress")
        .map(|e| e.data.body.clone())
        .collect();
    assert!(lines.iter().any(|b| b.contains("second line")), "{lines:?}");
}
