//! Model calls beside the steps of a turn (a title, a summary, being stuck, the check of a goal, memory's
//! questions): each is counted here, once, as it ends, whether or not what it said is of use (INV-usage-4).

#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::{Duration, Instant};

use anybot_provider::{ErrorKind, Event, ProviderError, Request, Usage};
use anybot_store::{Db, NewEvent};
use serde_json::{Value, json};

use crate::Gateway;
use crate::turn::Call;

/// What one call came to: what was said and used until its end, also when that was a failure.
#[derive(Default)]
pub(crate) struct Answer {
    pub text: String,
    pub calls: Vec<Call>,
    pub used: Usage,
    pub failed: Option<ProviderError>,
}

impl Answer {
    /// The words, or why there are none.
    pub fn words(self) -> Result<String, ProviderError> {
        self.failed.map_or(Ok(self.text), Err)
    }

    async fn read(&mut self, gateway: &Arc<dyn Gateway>, provider_id: i64, req: Request) {
        let mut rx = match gateway.chat(provider_id, req).await {
            Ok(rx) => rx,
            Err(e) => {
                self.failed = Some(e);
                return;
            }
        };
        while let Some(e) = rx.recv().await {
            match e {
                Event::TextDelta { text } => self.text.push_str(&text),
                Event::ToolCall {
                    id,
                    name,
                    args_json,
                } => self.calls.push(Call {
                    id,
                    name,
                    args_json,
                }),
                Event::Usage {
                    input,
                    output,
                    cache_read,
                    cache_write,
                } => {
                    self.used = Usage {
                        input,
                        output,
                        cache_read,
                        cache_write,
                    };
                }
                Event::Error { kind, message } => {
                    self.failed = Some(ProviderError { kind, message });
                    return;
                }
                Event::Done { .. } => return,
                _ => {}
            }
        }
    }
}

/// Add what one call used to a total.
pub(crate) fn add(total: &mut Usage, used: Usage) {
    total.input = total.input.saturating_add(used.input);
    total.output = total.output.saturating_add(used.output);
    total.cache_read = total.cache_read.saturating_add(used.cache_read);
    total.cache_write = total.cache_write.saturating_add(used.cache_write);
}

/// The body of a `model.call` that is no step of a turn: what it used, and why it failed.
pub(crate) fn call_body(
    provider_id: i64,
    model: &str,
    began: Instant,
    used: Usage,
    error: Option<&ProviderError>,
) -> Value {
    json!({
        "provider_id": provider_id,
        "model": model,
        "input": used.input,
        "output": used.output,
        "cache_read": used.cache_read,
        "cache_write": used.cache_write,
        "duration_ms": u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX),
        "error_kind": error.map(|e| e.kind.name()),
        "error_message": error.map(|e| anybot_provider::scrub(&e.message)),
    })
}

/// Asks models, and counts every call for what it is for.
#[derive(Clone)]
pub(crate) struct Meter {
    db: Db,
    gateway: Arc<dyn Gateway>,
    purpose: &'static str,
    bot: Option<i64>,
    /// The thread, turn and step whose task pays; none for work outside a turn.
    turn: Option<(i64, i64, u32)>,
}

impl Meter {
    /// Calls made outside any turn, for `bot` (a workflow's card has none).
    pub fn new(db: Db, gateway: Arc<dyn Gateway>, purpose: &'static str, bot: Option<i64>) -> Self {
        Self {
            db,
            gateway,
            purpose,
            bot,
            turn: None,
        }
    }

    /// The same, for a step of a turn.
    pub fn in_turn(mut self, thread: i64, turn: i64, step: u32) -> Self {
        self.turn = Some((thread, turn, step));
        self
    }

    /// One call, read to its end (`wait` at most) and counted.
    pub async fn ask(&self, provider_id: i64, req: Request, wait: Option<Duration>) -> Answer {
        let (began, model) = (Instant::now(), req.model.clone());
        let mut got = Answer::default();
        let read = got.read(&self.gateway, provider_id, req);
        let in_time = match wait {
            Some(wait) => tokio::time::timeout(wait, read).await.is_ok(),
            None => {
                read.await;
                true
            }
        };
        if !in_time {
            let mut e = ProviderError::new(ErrorKind::Temporary);
            e.message = "timed out".to_owned();
            got.failed = Some(e);
        }
        let mut body = call_body(provider_id, &model, began, got.used, got.failed.as_ref());
        body["purpose"] = json!(self.purpose);
        let mut e = NewEvent::new("model.call", "bot", body.to_string());
        e.bot_id = self.bot;
        if let Some((thread, turn, step)) = self.turn {
            e.thread_id = Some(thread);
            e.turn_id = Some(turn);
            e.step = Some(i64::from(step));
        }
        if let Err(e) = self.db.append(e).await {
            eprintln!("database error: {e}");
        }
        got
    }
}
