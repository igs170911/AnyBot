//! What the person does in the live view of a machine's screen, done and written down (FR-scr-15).

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use anybot_screen::{Error, Person};
use anybot_store::{Db, NewEvent};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::{desk_of, machine};
use crate::error::ApiError;
use crate::state::AppState;

/// A wheel that goes on turning is one record this long.
const WHEEL_NOTE_EVERY: Duration = Duration::from_secs(1);

/// The person of one page, driving the screen of the machine `id` (or the desktop of its own the Bot has in `thread`).
pub(super) struct Driver {
    id: i64,
    thread: Option<i64>,
    person: Person,
    notes: mpsc::UnboundedSender<NewEvent>,
    turned: Mutex<Option<Instant>>,
}

impl Driver {
    pub(super) fn new(db: Db, id: i64, thread: Option<i64>) -> Self {
        let (notes, mut rx) = mpsc::unbounded_channel();
        // written behind the person's back: the next input does not wait for the disk
        tokio::spawn(async move {
            while let Some(note) = rx.recv().await {
                if let Err(e) = db.append(note).await {
                    eprintln!("the record of a screen input was not written: {e}");
                }
            }
        });
        Self {
            id,
            thread,
            person: Person::default(),
            notes,
            turned: Mutex::default(),
        }
    }

    /// Do `body` (a move, a press, a turn of the wheel, a key, text, what is still held), told in the picture the
    /// page shows. Only while the person has the screen in their hands (FR-scr-15); this is the person, so the
    /// gate is not asked, and the record says what kind of input it was (never the text).
    pub(super) async fn input(&self, state: &AppState, body: &Value) -> Result<(), ApiError> {
        let m = machine(state, self.id).await?;
        if !state.screen_hold().is_taken(self.id) {
            // what was held is let go by itself once nothing more is done (INV-live-9)
            return match body["type"].as_str() {
                Some("held") => Ok(()),
                _ => Err(ApiError::clash("screen_not_taken")),
            };
        }
        if m.is_host {
            let desk = desk_of(state, &m, self.thread).await.map(|(_, d)| d);
            let screen = desk.unwrap_or_else(|| state.screen().backend().clone());
            let before = state.shows().before_screen(self.thread, body).await;
            let done = self.person.input(&screen, body).await;
            done.map_err(|e| not_done(&e))?;
            if let (Some(before), Some(thread)) = (before, self.thread) {
                state.shows().done(state, thread, body, before).await;
            }
        } else {
            let given = state.hub().live_input(self.id, None, body.clone()).await;
            given.map_err(|_| ApiError::clash("screen_none"))?;
        }
        self.note(body["type"].as_str().unwrap_or_default());
        Ok(())
    }

    /// Write down that the person did a `kind` of input. A pointer that only moved, and keys still held, are no record.
    fn note(&self, kind: &str) {
        if matches!(kind, "move" | "held") {
            return;
        }
        if kind == "wheel" {
            let mut turned = self.turned.lock().unwrap_or_else(PoisonError::into_inner);
            if turned.is_some_and(|t| t.elapsed() < WHEEL_NOTE_EVERY) {
                return;
            }
            *turned = Some(Instant::now());
        }
        let body = json!({ "machine": self.id, "input": kind }).to_string();
        let _ = self.notes.send(NewEvent::new("screen.input", "user", body));
    }
}

/// Why the screen did not take the person's input: the one press that would end the live view is told by its name.
fn not_done(e: &Error) -> ApiError {
    match e {
        Error::NotReady(n) if n.code == "stops_sharing" => ApiError::clash("screen_stops_sharing"),
        _ => ApiError::bad("screen_input"),
    }
}

#[cfg(test)]
mod tests;
