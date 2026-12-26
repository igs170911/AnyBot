//! Helpers for the tests of this crate: a temp database, a scripted fake
//! gateway, and event builders.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anybot_provider::{DoneReason, ErrorKind, Event, ProviderError, Request};
use anybot_store::{Db, NewBot, NewEvent};
use tokio::sync::mpsc;

use crate::{Agent, Gateway};
use anybot_tools::Toolbox;

pub mod lp;
pub mod scripted;

/// A fresh database under `target/`.
pub fn temp_db(name: &str) -> Db {
    let dir = anybot_store::scratch::path("agent-tests", name);
    Db::open(&dir).unwrap()
}

/// One step of a scripted answer.
#[derive(Clone)]
pub enum Step {
    Text(&'static str),
    /// A piece of a tool call's arguments, still being written.
    ArgsPiece(&'static str),
    /// Like `ArgsPiece` for a piece made at run time.
    ArgsText(String),
    /// The whole call `c1` of the tool `t`, with these arguments.
    Call(String),
    /// The call ends at the output limit.
    Length,
    Wait(Duration),
    /// Wait until the test calls `notify_one` on it.
    Gate(Arc<tokio::sync::Notify>),
    /// Wait for a permit from the semaphore (the test adds permits).
    Pass(Arc<tokio::sync::Semaphore>),
    /// Never send anything more, never close.
    Hang,
    Usage(u64, u64),
    /// A plan allowance reading: kind and percent.
    Plan(&'static str, f64),
    /// An external agent says how long its own conversation is, and what it reads at most.
    Context(u64, u64),
    Done,
    Fail(ErrorKind),
    /// A line for the chat (an external agent was stopped).
    Notice(&'static str),
    /// A remark shown with the answer.
    Note(&'static str),
}

impl Step {
    /// The event the step sends; `None` for a step that only waits.
    fn event(self) -> Option<Event> {
        let call = |t: &str| (String::from("c1"), t.to_owned());
        Some(match self {
            Self::Text(t) => Event::TextDelta { text: t.into() },
            Self::ArgsPiece(d) => Self::ArgsText(d.into()).event()?,
            Self::ArgsText(delta) => {
                let (id, name) = call("t");
                Event::ToolArgsDelta { id, name, delta }
            }
            Self::Call(args_json) => {
                let (id, name) = call("t");
                Event::ToolCall {
                    id,
                    name,
                    args_json,
                }
            }
            Self::Length => Event::Done {
                reason: DoneReason::Length,
            },
            Self::Wait(_) | Self::Gate(_) | Self::Pass(_) | Self::Hang => return None,
            Self::Usage(i, o) => Event::Usage {
                input: i,
                output: o,
                cache_read: 0,
                cache_write: 0,
            },
            Self::Context(used, size) => Event::ContextUsage { used, size },
            Self::Plan(k, p) => Event::PlanUsage {
                kind: k.into(),
                percent: Some(p),
                resets_at_ms: Some(1_800_000_000_000),
                status: "allowed".into(),
            },
            Self::Done => Event::Done {
                reason: DoneReason::Stop,
            },
            Self::Fail(k) => Event::error(ProviderError::new(k)),
            Self::Notice(t) => Event::Notice { text: t.into() },
            Self::Note(t) => Event::Note { text: t.into() },
        })
    }
}

/// What a scripted service does with each call, by provider id.
#[derive(Default)]
pub struct Fake {
    scripts: Mutex<HashMap<i64, Vec<Step>>>,
    /// The answers to the first requests, one script each, before `scripts` answers (a model that asks for a tool and then
    /// answers).
    sequence: Mutex<HashMap<i64, std::collections::VecDeque<Vec<Step>>>>,
    /// Used instead of `scripts` when the request carries a picture.
    image_scripts: Mutex<HashMap<i64, Vec<Step>>>,
    /// Requests of turns seen, as (provider id, request).
    pub seen: Mutex<Vec<(i64, Request)>>,
    /// Requests for thread titles seen (they set `max_tokens`).
    pub titles: Mutex<Vec<(i64, Request)>>,
    title_steps: Mutex<Option<Vec<Step>>>,
    /// Like `title_steps`, for one provider only (wins over it).
    title_steps_of: Mutex<HashMap<i64, Vec<Step>>>,
}

impl Fake {
    pub fn script(&self, provider: i64, steps: Vec<Step>) {
        self.scripts.lock().unwrap().insert(provider, steps);
    }

    /// What the provider does with its first requests, one script for each; later ones go by `script`.
    pub fn script_then(&self, provider: i64, steps: Vec<Vec<Step>>) {
        self.sequence.lock().unwrap().insert(provider, steps.into());
    }

    /// What the provider does with a request that carries a picture.
    pub fn script_with_image(&self, provider: i64, steps: Vec<Step>) {
        self.image_scripts.lock().unwrap().insert(provider, steps);
    }

    /// What the model answers when asked for a title.
    pub fn title_script(&self, steps: Vec<Step>) {
        *self.title_steps.lock().unwrap() = Some(steps);
    }

    /// What one provider answers when asked for a title (or any one-off question).
    pub fn title_script_for(&self, provider: i64, steps: Vec<Step>) {
        self.title_steps_of.lock().unwrap().insert(provider, steps);
    }

    pub fn title_calls(&self) -> Vec<(i64, Request)> {
        self.titles.lock().unwrap().clone()
    }

    pub fn calls(&self) -> Vec<(i64, Request)> {
        self.seen.lock().unwrap().clone()
    }
}

impl Gateway for Fake {
    fn chat(
        &self,
        provider_id: i64,
        req: Request,
    ) -> Pin<Box<dyn Future<Output = Result<mpsc::Receiver<Event>, ProviderError>> + Send + '_>>
    {
        let steps = if req.max_tokens.is_some() {
            self.titles.lock().unwrap().push((provider_id, req));
            let own = self
                .title_steps_of
                .lock()
                .unwrap()
                .get(&provider_id)
                .cloned();
            let own = own.or_else(|| self.title_steps.lock().unwrap().clone());
            own.unwrap_or_else(|| vec![Step::Text("標題"), Step::Done])
        } else {
            let with_image = req.messages.iter().any(anybot_provider::Message::has_image);
            self.seen.lock().unwrap().push((provider_id, req));
            let images = self
                .image_scripts
                .lock()
                .unwrap()
                .get(&provider_id)
                .cloned();
            let scripts = self.scripts.lock().unwrap();
            let next = self
                .sequence
                .lock()
                .unwrap()
                .get_mut(&provider_id)
                .and_then(std::collections::VecDeque::pop_front);
            let own = next.or_else(|| {
                images
                    .filter(|_| with_image)
                    .or_else(|| scripts.get(&provider_id).cloned())
            });
            own.unwrap_or_else(|| vec![Step::Text("好"), Step::Done])
        };
        Box::pin(async move {
            let (tx, rx) = mpsc::channel(16);
            tokio::spawn(async move {
                for s in steps {
                    match &s {
                        Step::Wait(d) => tokio::time::sleep(*d).await,
                        Step::Gate(n) => n.notified().await,
                        Step::Pass(sem) => {
                            if let Ok(p) = sem.acquire().await {
                                p.forget();
                            }
                        }
                        Step::Hang => tokio::time::sleep(Duration::from_secs(600)).await,
                        _ => {}
                    }
                    let Some(ev) = s.event() else {
                        continue;
                    };
                    if tx.send(ev).await.is_err() {
                        return;
                    }
                }
            });
            Ok(rx)
        })
    }
}

/// A database, a fake gateway, an agent, and a Bot with models on the
/// given provider ids (the first is the main model). Providers are real rows.
pub struct Setup {
    pub db: Db,
    pub fake: Arc<Fake>,
    pub agent: Agent,
    pub bot: i64,
    pub thread: i64,
}

/// The built-in tools behind a gate that allows everything.
pub fn open_toolbox() -> Toolbox {
    Toolbox::default().with_gate(Arc::new(anybot_tools::test_support::AllowAll))
}

pub async fn setup(name: &str, providers: usize) -> Setup {
    let fake = Arc::new(Fake::default());
    let (db, agent, bot, thread) = build(name, providers, fake.clone(), open_toolbox()).await;
    Setup {
        db,
        fake,
        agent,
        bot,
        thread,
    }
}

/// Like [`setup`] with a gateway and toolbox of the test's own.
pub async fn build(
    name: &str,
    providers: usize,
    gateway: Arc<dyn Gateway>,
    tools: Toolbox,
) -> (Db, Agent, i64, i64) {
    build_with(
        name,
        providers,
        gateway,
        tools,
        Arc::new(anybot_tools::NoContext),
    )
    .await
}

/// Like [`build`] with a prompt context (skills, memory) of the test's own.
pub async fn build_with(
    name: &str,
    providers: usize,
    gateway: Arc<dyn Gateway>,
    tools: Toolbox,
    context: Arc<dyn anybot_tools::PromptContext>,
) -> (Db, Agent, i64, i64) {
    let db = temp_db(name);
    let agent = Agent::with_toolbox(db.clone(), gateway, tools).with_prompt_context(context);
    let mut models = Vec::new();
    for i in 0..providers {
        let p = db
            .add_provider(anybot_store::NewProvider::api(
                format!("服務{i}"),
                "openai",
                "http://127.0.0.1:1",
            ))
            .await
            .unwrap();
        models.push(anybot_store::BotModel {
            rank: 0,
            provider_id: p.id,
            model: format!("m{i}"),
            thinking: "auto".into(),
        });
    }
    let bot = db
        .create_bot(NewBot {
            name: "測試".into(),
            description: String::new(),
            instructions: "你是測試".into(),
            face: anybot_core::face_from_name("測試"),
            pinned: true,
            sort: None,
            group_id: None,
        })
        .await
        .unwrap()
        .id;
    db.set_bot_models(bot, models).await.unwrap();
    let thread = db.thread_for_bot(bot).await.unwrap().unwrap().id;
    (db, agent, bot, thread)
}

/// An event of a thread.
pub fn ev(thread: i64, turn: Option<i64>, kind: &str, body: &serde_json::Value) -> NewEvent {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    e.thread_id = Some(thread);
    e.turn_id = turn;
    e
}

/// Kinds of all events of the thread, in order (no deltas).
async fn all_kinds(db: &Db, thread: i64) -> Vec<String> {
    db.thread_history(thread)
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.data.kind)
        .collect()
}

/// Kinds of the events of the thread's turns, in order (no deltas, and not
/// the title, which arrives whenever the model gets to it).
pub async fn kinds(db: &Db, thread: i64) -> Vec<String> {
    let mut k = all_kinds(db, thread).await;
    k.retain(|k| k != "thread.titled");
    k
}

/// Wait until the thread has an event of `kind` in count `n`.
pub async fn wait_for(db: &Db, thread: i64, kind: &str, n: usize) {
    for _ in 0..400 {
        let got = all_kinds(db, thread).await;
        if got.iter().filter(|k| *k == kind).count() >= n {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let got = all_kinds(db, thread).await;
    unreachable!("timed out waiting for {n} x {kind}; have {got:?}");
}

/// Wait until no turn of the thread runs any more (a turn lets go of the
/// thread a moment after storing `turn.ended`).
pub async fn wait_idle(s: &Setup) {
    for _ in 0..400 {
        if !s.agent.is_running(s.thread) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    unreachable!("timed out waiting for the thread to be idle");
}

/// Wait until the first turn has stored some text.
pub async fn wait_delta(s: &Setup) {
    for _ in 0..400 {
        let d = s.db.turn_deltas(s.thread, 1, u64::MAX).await.unwrap();
        if !d.is_empty() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    unreachable!("no text arrived");
}

/// Another thread of the Bot.
pub async fn new_thread(s: &Setup) -> i64 {
    s.db.create_thread(s.bot).await.unwrap().unwrap().id
}
