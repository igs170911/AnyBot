//! Helpers for the tests of the crates built on these interfaces: a temp
//! database with a Bot and a thread, a gate that allows everything and a
//! permit check that takes any permit (enable the `test-support` feature).
//! Never in a build of the program.

mod words_embedder;

use anybot_store::{BotModel, Db, NewBot, NewProvider};

use serde_json::Value;
pub use words_embedder::{AXES, WordsEmbedder};

use crate::{BoxFuture, Gate, GateCall, Permit, PermitCheck, ToolContext, Verdict};

/// A gate that allows everything with an unsigned permit.
#[derive(Debug, Clone, Copy, Default)]
pub struct AllowAll;

impl Gate for AllowAll {
    fn check<'a>(&'a self, _call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Allow(Permit::unchecked()) })
    }
}

/// A permit check that takes any permit.
#[derive(Debug, Clone, Copy, Default)]
pub struct AcceptAll;

impl PermitCheck for AcceptAll {
    fn verify(&self, _tool: &str, _args: &Value, _ctx: &ToolContext) -> Result<(), String> {
        Ok(())
    }
}

/// The value, or stop the test with `what` (this module is not test code to clippy, so no `unwrap`).
fn ok<T, E: std::fmt::Debug>(r: Result<T, E>, what: &str) -> T {
    match r {
        Ok(v) => v,
        Err(e) => unreachable!("{what}: {e:?}"),
    }
}

/// A fresh database under the workspace's `target/`.
pub fn temp_db(name: &str) -> Db {
    let dir = anybot_store::scratch::path("agent-tests", name);
    ok(Db::open(&dir), "open the test database")
}

/// A database with a Bot (and its thread) whose models are `providers` real provider rows.
pub struct Setup {
    pub db: Db,
    pub bot: i64,
    pub thread: i64,
}

pub async fn setup(name: &str, providers: usize) -> Setup {
    let db = temp_db(name);
    let mut models = Vec::new();
    for i in 0..providers {
        let p = ok(
            db.add_provider(NewProvider::api(
                format!("服務{i}"),
                "openai",
                "http://127.0.0.1:1",
            ))
            .await,
            "add a provider",
        );
        models.push(BotModel {
            rank: 0,
            provider_id: p.id,
            model: format!("m{i}"),
            thinking: "auto".into(),
        });
    }
    let bot = ok(
        db.create_bot(NewBot {
            name: "測試".into(),
            description: String::new(),
            instructions: "你是測試".into(),
            face: anybot_core::face_from_name("測試"),
            pinned: true,
            sort: None,
            group_id: None,
        })
        .await,
        "create a Bot",
    )
    .id;
    ok(db.set_bot_models(bot, models).await, "set the models");
    let thread = ok(db.thread_for_bot(bot).await, "find the thread").map_or(0, |t| t.id);
    Setup { db, bot, thread }
}

impl Setup {
    /// What a tool of this thread's turn 1 runs with, and the stop switch.
    pub fn ctx(&self, call_id: &str) -> (crate::ToolContext, tokio::sync::watch::Sender<bool>) {
        let (tx, stop) = tokio::sync::watch::channel(false);
        let ctx = crate::ToolContext {
            db: self.db.clone(),
            bot_id: self.bot,
            thread_id: self.thread,
            turn_id: 1,
            step: 1,
            call_id: call_id.into(),
            stop,
            permit: crate::Permit::unchecked(),
            sees: false,
            more: None,
        };
        (ctx, tx)
    }

    /// The bodies of this thread's events of `kind`, oldest first.
    pub async fn bodies(&self, kind: &str) -> Vec<serde_json::Value> {
        let got = ok(
            self.db
                .thread_events_of_kind(self.thread, kind, 0, u64::MAX)
                .await,
            "read events",
        );
        got.iter()
            .map(|e| serde_json::from_str(&e.data.body).unwrap_or_default())
            .collect()
    }
}

/// A tool that takes the items of its `steps` array one by one (to test what wraps a tool keeps of that).
#[derive(Debug, Clone, Copy, Default)]
pub struct StepsTool;

impl crate::Tool for StepsTool {
    fn name(&self) -> &str {
        "steps_tool"
    }
    fn description(&self) -> &str {
        "test"
    }
    fn schema(&self) -> Value {
        serde_json::json!({ "type": "object" })
    }
    fn items_field(&self, _args: &Value) -> Option<&'static str> {
        Some("steps")
    }
    fn run(&self, _a: Value, _c: ToolContext) -> BoxFuture<'_, crate::ToolOutput> {
        Box::pin(async { crate::ToolOutput::ok("") })
    }
}
