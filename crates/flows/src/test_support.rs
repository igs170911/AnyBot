//! A scripted stand-in for the Bots and models, for the engine's tests: it
//! controls timing (who has started, when an answer comes) exactly.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anybot_store::Db;
use tokio::sync::watch;

use crate::hands::{Answer, BotAsk, BoxFuture, Fail, Hands, OutputAsk};
use crate::{Flows, Graph};

/// Polls of 10 ms a test waits for something before it gives up: a minute, so a loaded machine
/// (a whole workspace of tests on two cores) is never mistaken for a hang. A pass never waits this long.
pub const WAIT_STEPS: usize = 6000;

/// What the fake saw and how it answers.
#[derive(Default)]
pub struct Script {
    /// Every Bot ask, in order.
    pub asks: Vec<BotAsk>,
    /// Bots that have started and not answered.
    pub open: usize,
    /// The most Bots open at once.
    pub most_open: usize,
    /// Answer of each Bot (else `answer from <bot>`).
    pub answers: HashMap<i64, String>,
    /// Bots that fail with these words.
    pub fails: HashMap<i64, String>,
    /// Bots whose answer waits until `release` is notified.
    pub held: Vec<i64>,
    /// Model answers by model name.
    pub models: HashMap<String, String>,
    /// Outputs given.
    pub outputs: Vec<OutputAsk>,
    /// What a watched page shows, or why it cannot be read; each look takes the newest.
    pub page: Option<Result<String, String>>,
    /// The addresses looked at.
    pub looked: Vec<String>,
    /// Threads stopped.
    pub stopped: Vec<i64>,
}

/// The fake hands.
#[derive(Clone)]
pub struct Fake {
    pub script: Arc<Mutex<Script>>,
    /// Held Bots answer once this is true.
    pub release: Arc<watch::Sender<bool>>,
}

impl Default for Fake {
    fn default() -> Self {
        Self {
            script: Arc::default(),
            release: Arc::new(watch::channel(false).0),
        }
    }
}

impl Fake {
    /// Let the held Bots answer.
    pub fn let_go(&self) {
        self.release.send_replace(true);
    }

    /// Wait (at most 60 s) until `n` Bots have started and not answered.
    pub async fn open(&self, n: usize) {
        for _ in 0..WAIT_STEPS {
            if self.with(|s| s.open) >= n {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        unreachable!("{n} Bots never worked at once");
    }

    pub fn with<R>(&self, f: impl FnOnce(&mut Script) -> R) -> R {
        f(&mut self.script.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Threads are numbered 1000 + the ask's place; the Bot is kept in the key.
fn bot_of(thread: i64, asks: &[BotAsk]) -> i64 {
    asks.get(usize::try_from(thread - 1000).unwrap_or(0))
        .map_or(0, |a| a.bot)
}

impl Hands for Fake {
    fn start_bot(&self, ask: BotAsk) -> BoxFuture<'_, Result<i64, Fail>> {
        Box::pin(async move {
            let t = self.with(|s| {
                s.asks.push(ask);
                s.open += 1;
                s.most_open = s.most_open.max(s.open);
                999 + s.asks.len() as i64
            });
            Ok(t)
        })
    }

    fn bot_answer(&self, thread: i64) -> BoxFuture<'_, Result<Answer, Fail>> {
        Box::pin(async move {
            let bot = self.with(|s| bot_of(thread, &s.asks));
            if self.with(|s| s.held.contains(&bot)) {
                let _ = self.release.subscribe().wait_for(|go| *go).await;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
            self.with(|s| {
                s.open = s.open.saturating_sub(1);
                if let Some(f) = s.fails.get(&bot) {
                    return Err(Fail(f.clone()));
                }
                let text = s
                    .answers
                    .get(&bot)
                    .cloned()
                    .unwrap_or(format!("answer from {bot}"));
                Ok(Answer {
                    text,
                    files: vec![format!("file-{bot}")],
                })
            })
        })
    }

    fn stop_bot(&self, thread: i64) {
        self.with(|s| s.stopped.push(thread));
    }

    fn ask_model(
        &self,
        _p: i64,
        model: String,
        _s: String,
        _q: String,
    ) -> BoxFuture<'_, Result<String, Fail>> {
        Box::pin(async move {
            self.with(|s| s.models.get(&model).cloned().ok_or(Fail("no model".into())))
        })
    }

    fn read_page(&self, url: String) -> BoxFuture<'_, Result<String, Fail>> {
        Box::pin(async move {
            self.with(|s| {
                s.looked.push(url);
                s.page
                    .clone()
                    .unwrap_or_else(|| Err("no page".into()))
                    .map_err(Fail)
            })
        })
    }

    fn output(&self, out: OutputAsk) -> BoxFuture<'_, Result<(), Fail>> {
        Box::pin(async move {
            self.with(|s| s.outputs.push(out));
            Ok(())
        })
    }
}

/// A database with one workflow holding `g`, and an engine on the fake.
pub async fn setup(name: &str, g: &Graph) -> (Db, Flows, Fake, i64) {
    let db = Db::open(&anybot_store::scratch::dir("flows-tests", name)).unwrap();
    let flow = db
        .create_flow("晨報", &serde_json::to_string(g).unwrap())
        .await
        .unwrap();
    let fake = Fake::default();
    let flows = Flows::new(db.clone(), Arc::new(fake.clone()));
    (db, flows, fake, flow.id)
}

/// Wait (at most 60 s) until the run has ended for good or waits.
pub async fn settled(db: &Db, run: i64) -> anybot_store::FlowRun {
    until(db, run, &["done", "failed", "stopped", "waiting"]).await
}

/// Wait (at most 60 s) until the run has ended for good. For after a go-on or a stop: the run still
/// says it waits until its driver has woken up.
pub async fn finished(db: &Db, run: i64) -> anybot_store::FlowRun {
    until(db, run, &["done", "failed", "stopped"]).await
}

async fn until(db: &Db, run: i64, states: &[&str]) -> anybot_store::FlowRun {
    for _ in 0..WAIT_STEPS {
        let r = db.flow_run(run).await.unwrap().unwrap();
        if states.contains(&r.state.as_str()) {
            return r;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    unreachable!("run {run} did not reach any of {states:?}")
}
