//! The question card (FR-chat-16): the Bot asks the user something, with a
//! few choices or none, and its turn waits for the answer.
//!
//! The card is the pair of events `loop.paused` (`kind: "ask"`, the question
//! and the choices) and `loop.resolved` (`kind: "ask"`), the same pair the
//! step-limit and stuck cards use, so the chat, the tasks page and the
//! notifications treat it like them. The answer comes in through
//! [`Questions::answer`]; the result the model gets is the user's own words.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::oneshot;

use crate::{BoxFuture, Tool, ToolContext, ToolOutput};

/// How long a question waits (the same as the other cards).
pub const ASK_WAIT: Duration = Duration::from_secs(30 * 60);

/// Most choices a card shows.
const MAX_CHOICES: usize = 6;

/// The open question of each thread: its call and where the answer goes.
type Open = HashMap<i64, (String, oneshot::Sender<String>)>;

/// The questions waiting for an answer. Cheap to clone; clones share them.
#[derive(Clone)]
pub struct Questions {
    open: Arc<Mutex<Open>>,
    wait: Arc<Mutex<Duration>>,
}

impl Default for Questions {
    fn default() -> Self {
        Self {
            open: Arc::default(),
            wait: Arc::new(Mutex::new(ASK_WAIT)),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Questions {
    /// Answer the thread's open question. `false` if none waits.
    pub fn answer(&self, thread_id: i64, text: String) -> bool {
        let sender = lock(&self.open).remove(&thread_id);
        sender.is_some_and(|(_, tx)| tx.send(text).is_ok())
    }

    /// Whether the thread has a question open.
    pub fn waits(&self, thread_id: i64) -> bool {
        lock(&self.open).contains_key(&thread_id)
    }

    /// How long a question waits from now on (tests make it short).
    pub fn set_wait(&self, d: Duration) {
        *lock(&self.wait) = d;
    }

    /// The `ask_user` tool, answered through these questions.
    pub fn tool(&self) -> Arc<dyn Tool> {
        Arc::new(AskUser { q: self.clone() })
    }

    /// Get ready for the answer; `None` while the thread has a question open.
    fn open(&self, thread_id: i64, call_id: &str) -> Option<(oneshot::Receiver<String>, Taken)> {
        let mut open = lock(&self.open);
        if open.contains_key(&thread_id) {
            return None;
        }
        let (tx, rx) = oneshot::channel();
        open.insert(thread_id, (call_id.to_owned(), tx));
        let taken = Taken {
            q: self.clone(),
            thread_id,
            call_id: call_id.to_owned(),
        };
        Some((rx, taken))
    }
}

/// Takes the question off the open list however waiting ends.
struct Taken {
    q: Questions,
    thread_id: i64,
    call_id: String,
}

impl Drop for Taken {
    fn drop(&mut self) {
        let mut open = lock(&self.q.open);
        if open
            .get(&self.thread_id)
            .is_some_and(|(c, _)| *c == self.call_id)
        {
            open.remove(&self.thread_id);
        }
    }
}

/// The question and the choices, or why they do not fit.
fn read(args: &Value) -> Result<(String, Vec<String>), String> {
    let question = args["question"].as_str().unwrap_or_default().trim();
    if question.is_empty() {
        return Err(crate::words::ASK_EMPTY.to_owned());
    }
    let mut choices: Vec<String> = Vec::new();
    for c in args["choices"].as_array().into_iter().flatten() {
        let c = c.as_str().unwrap_or_default().trim();
        if !c.is_empty() && !choices.iter().any(|x| x == c) {
            choices.push(c.to_owned());
        }
    }
    if choices.len() > MAX_CHOICES {
        return Err(crate::words::too_many_choices(choices.len(), MAX_CHOICES));
    }
    Ok((question.to_owned(), choices))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

struct AskUser {
    q: Questions,
}

impl Questions {
    /// Show a question card for this call's thread and wait for the answer (or
    /// stop, or the wait running out). `Ok` is the user's own words; `Err` says in
    /// words for the model why there is no answer. Used by `ask_user` and by tools
    /// that must ask something themselves (the browser's check before publishing).
    pub async fn ask_card(
        &self,
        question: String,
        choices: Vec<String>,
        ctx: ToolContext,
    ) -> Result<String, String> {
        self.ask_card_until(question, choices, None, ctx, std::future::pending())
            .await
            .map(|(text, _)| text)
    }

    /// [`Questions::ask_card`] that also ends when `seen` does (the screen shows the person has
    /// done it, #562): the card is closed then, and the second value is `true`. `show` is the
    /// picture the card opens for the person (`browser`, or `screen:<machine id>`, #670).
    pub async fn ask_card_until(
        &self,
        question: String,
        choices: Vec<String>,
        show: Option<String>,
        mut ctx: ToolContext,
        seen: impl std::future::Future<Output = String>,
    ) -> Result<(String, bool), String> {
        let wait = *lock(&self.wait);
        let Some((rx, _taken)) = self.open(ctx.thread_id, &ctx.call_id) else {
            return Err(crate::words::ASK_BUSY.to_owned());
        };
        let deadline = now_ms() + i64::try_from(wait.as_millis()).unwrap_or(i64::MAX);
        let mut card = json!({
            "kind": "ask",
            "id": ctx.call_id,
            "question": question,
            "choices": choices,
            "deadline_ms": deadline,
        });
        if let Some(show) = show {
            card["show"] = json!(show);
        }
        if let Err(e) = ctx.emit("loop.paused", &card).await {
            return Err(crate::words::ask_not_shown(&e.to_string()));
        }
        let (decision, out) = tokio::select! {
            got = rx => match got {
                Ok(text) => ("answer", Ok((text, false))),
                Err(_) => ("stop", Err(crate::words::ASK_STOPPED.to_owned())),
            },
            text = seen => ("seen", Ok((text, true))),
            () = tokio::time::sleep(wait) => {
                let minutes = wait.as_secs().div_ceil(60);
                ("timeout", Err(crate::words::no_answer(minutes)))
            }
            () = ctx.cancelled() => return Err(crate::words::ASK_STOPPED.to_owned()),
        };
        let done = json!({ "kind": "ask", "id": ctx.call_id, "decision": decision });
        // the result still reaches the model; a lost event only leaves the card up until the turn ends
        let _ = ctx.emit("loop.resolved", &done).await;
        out
    }
}

impl AskUser {
    async fn ask(&self, question: String, choices: Vec<String>, ctx: ToolContext) -> ToolOutput {
        match self.q.ask_card(question, choices, ctx).await {
            Ok(text) => ToolOutput::ok(crate::words::answered(&text)),
            Err(e) => ToolOutput::error(e),
        }
    }
}

impl Tool for AskUser {
    fn name(&self) -> &str {
        "ask_user"
    }
    fn description(&self) -> &str {
        crate::words::ASK_DESC
    }
    fn notes(&self) -> &[crate::Note] {
        crate::words::ASK_NOTES
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "question": { "type": "string", "description": crate::words::ASK_QUESTION },
                "choices": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": crate::words::ASK_CHOICES,
                },
            },
            "required": ["question"],
        })
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        let read = crate::args::coerce(&self.schema(), args).and_then(|a| read(&a));
        Box::pin(async move {
            match read {
                Ok((question, choices)) => self.ask(question, choices, ctx).await,
                Err(e) => ToolOutput::error(e),
            }
        })
    }
}

#[cfg(test)]
mod tests;
