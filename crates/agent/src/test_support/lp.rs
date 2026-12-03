//! A bot with a scripted model and fake tools, and the checks the loop tests share.

use std::sync::Arc;

use anybot_provider::Request;
use anybot_store::{Db, Event};
use serde_json::Value;

use super::scripted::{Reply, Scripted};
use super::{build, wait_for};
use crate::{Agent, SendMode};
use anybot_tools::{Gate, Tool, Toolbox};

/// One Bot whose model is a rule and whose tools are fakes.
pub struct L {
    pub db: Db,
    pub agent: Agent,
    pub bot: i64,
    pub thread: i64,
    pub gw: Arc<Scripted>,
}

pub async fn lp(
    name: &str,
    tools: Vec<Arc<dyn Tool>>,
    gate: Option<Arc<dyn Gate>>,
    rule: impl Fn(&Request) -> Reply + Send + Sync + 'static,
) -> L {
    let gw = Scripted::new(rule);
    let mut tb = Toolbox::empty().with_gate(Arc::new(anybot_tools::test_support::AllowAll));
    for t in tools {
        tb.register(t);
    }
    if let Some(g) = gate {
        tb = tb.with_gate(g);
    }
    let (db, agent, bot, thread) = build(name, 1, gw.clone(), tb).await;
    L {
        db,
        agent,
        bot,
        thread,
        gw,
    }
}

impl L {
    pub async fn say(&self, id: &str, text: &str) {
        self.agent
            .send(self.thread, id.into(), text.into(), SendMode::Queue)
            .await
            .unwrap();
    }

    pub async fn events(&self) -> Vec<Event> {
        self.db.thread_history(self.thread).await.unwrap()
    }

    pub async fn kinds(&self) -> Vec<String> {
        self.events()
            .await
            .into_iter()
            .map(|e| e.data.kind)
            .collect()
    }

    /// Events of one kind, as JSON bodies.
    pub async fn bodies(&self, kind: &str) -> Vec<Value> {
        self.events()
            .await
            .into_iter()
            .filter(|e| e.data.kind == kind)
            .map(|e| serde_json::from_str(&e.data.body).unwrap())
            .collect()
    }

    pub async fn wait(&self, kind: &str, n: usize) {
        wait_for(&self.db, self.thread, kind, n).await;
    }

    /// Wait until no turn of the thread runs any more: a turn lets go of
    /// the thread a moment after storing `turn.ended`, and until then the
    /// thread is busy (a summary asked for in between is refused).
    pub async fn idle(&self) {
        for _ in 0..400 {
            if !self.agent.is_running(self.thread) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        unreachable!("timed out waiting for the thread to be idle");
    }

    /// Set a setting of the Bot.
    pub async fn set(&self, key: &str, v: Value) {
        let target = anybot_store::Target::Bot(self.bot);
        self.db.set_setting(key, target, v, "test").await.unwrap();
    }

    /// Change the loop's internal values (wiki 103 made them internal).
    pub fn tune(&self, f: impl FnOnce(&mut crate::looping::Tuning)) {
        f(&mut crate::agent::lock(&self.agent.inner.tuning));
    }

    /// How the last turn ended.
    pub async fn ended(&self) -> Value {
        self.bodies("turn.ended").await.pop().unwrap()
    }
}
