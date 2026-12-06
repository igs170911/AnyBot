//! The background tidying of memory (FR-mem-26, 28, NFR-mem-4): after a turn a conversation is read once it has been quiet, and what is worth keeping goes into notes.

mod apply;
mod journal;
mod rule;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anybot_store::{Db, Event, ViewCtx};
use anybot_tools::{BoxFuture, Curator, ModelAsk};
use serde_json::{Value, json};

use crate::search::{Ask, search};
use crate::words;
use crate::{Memory, now_ms};

pub use apply::{Item, parse};

/// How long a conversation must be quiet before it is tidied (FR-mem-26).
pub const IDLE: Duration = Duration::from_secs(120);
/// Longest piece of one message shown to the model, in characters.
const PIECE_CHARS: usize = 1500;
/// Most of the conversation shown to the model, in characters; the newest is kept.
const CONVERSATION_CHARS: usize = 12_000;
/// How many related chunks the model is shown.
const RELATED: usize = 8;
/// The setting that turns the tidying off (FR-mem-28).
pub const SETTING: &str = "bot.memory.curate";

/// How many seconds the local time is ahead of UTC at a moment (milliseconds since the epoch).
pub type Zone = Arc<dyn Fn(i64) -> i64 + Send + Sync>;

/// This computer's own time zone, daylight saving included.
fn local_zone() -> Zone {
    use chrono::{Local, Offset, TimeZone};
    Arc::new(|ms| {
        Local
            .timestamp_millis_opt(ms)
            .single()
            .map_or(0, |t| i64::from(t.offset().fix().local_minus_utc()))
    })
}

type Locks = Mutex<HashMap<i64, Arc<tokio::sync::Mutex<()>>>>;

struct Inner {
    db: Db,
    mem: Memory,
    ask: Arc<dyn ModelAsk>,
    idle: Duration,
    /// The time zone days and the nightly hour are counted in.
    zone: Zone,
    /// How many turns of each thread ended; a waiting task runs only if no newer one did.
    turns: Mutex<HashMap<i64, u64>>,
    /// One tidying of a thread at a time.
    running: Locks,
}

/// Tidies conversations into notes in the background and writes the daily journal.
#[derive(Clone)]
pub struct Curation {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for Curation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Curation")
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The text of a message event.
fn text_of(e: &Event) -> Option<String> {
    let v: Value = serde_json::from_str(&e.data.body).ok()?;
    let t = v.get("text")?.as_str()?.trim();
    (!t.is_empty()).then(|| t.chars().take(PIECE_CHARS).collect())
}

/// What the person and the Bot said in `events`, as lines for the model (the newest kept when long).
pub(crate) fn conversation(events: &[Event]) -> String {
    let lines: Vec<String> = events
        .iter()
        .filter_map(|e| match e.data.kind.as_str() {
            "chat.user" => text_of(e).map(|t| words::curate_user(&t)),
            "text.done" => text_of(e).map(|t| words::curate_bot(&t)),
            _ => None,
        })
        .collect();
    let mut keep = Vec::new();
    let mut used = 0;
    for l in lines.iter().rev() {
        used += l.chars().count();
        if used > CONVERSATION_CHARS && !keep.is_empty() {
            break;
        }
        keep.push(l.as_str());
    }
    keep.reverse();
    keep.join("\n\n")
}

impl Curation {
    /// Tidying for the notes in `db`: `mem` refuses secrets, `ask` talks to a Bot's model.
    pub fn new(db: Db, mem: Memory, ask: Arc<dyn ModelAsk>) -> Self {
        Self {
            inner: Arc::new(Inner {
                db,
                mem,
                ask,
                idle: IDLE,
                zone: local_zone(),
                turns: Mutex::new(HashMap::new()),
                running: Mutex::new(HashMap::new()),
            }),
        }
    }

    fn rebuilt(&self, idle: Duration, zone: Zone) -> Self {
        let i = &self.inner;
        Self {
            inner: Arc::new(Inner {
                db: i.db.clone(),
                mem: i.mem.clone(),
                ask: i.ask.clone(),
                idle,
                zone,
                turns: Mutex::new(HashMap::new()),
                running: Mutex::new(HashMap::new()),
            }),
        }
    }

    /// Wait this long instead of [`IDLE`] (tests).
    #[must_use]
    pub fn with_idle(self, idle: Duration) -> Self {
        let zone = self.inner.zone.clone();
        self.rebuilt(idle, zone)
    }

    /// Count days in another time zone than this computer's (tests).
    #[must_use]
    pub fn with_zone(self, zone: Zone) -> Self {
        let idle = self.inner.idle;
        self.rebuilt(idle, zone)
    }

    /// `ms` (UTC) as milliseconds on this computer's wall clock.
    pub(crate) fn local_ms(&self, ms: i64) -> i64 {
        ms + (self.inner.zone)(ms) * 1000
    }

    /// The hour of the day (0 to 23) it is here at `ms`.
    pub fn local_hour(&self, ms: i64) -> i64 {
        self.local_ms(ms).div_euclid(3_600_000).rem_euclid(24)
    }

    /// Whether the Bot lets its conversations be tidied (FR-mem-28; on unless turned off).
    pub(crate) async fn enabled(&self, bot: i64) -> bool {
        let ctx = ViewCtx {
            bot: Some(bot),
            device: None,
        };
        self.inner
            .db
            .get_setting(SETTING, ctx)
            .await
            .map_or(true, |(v, _)| v.as_bool().unwrap_or(true))
    }

    /// Tidy one thread now: what it said since the last time goes through the model
    /// and the worth-keeping part into notes. Returns how many notes changed.
    pub async fn curate_thread(&self, thread: i64) -> crate::notes::Result<usize> {
        let gate = lock(&self.inner.running).entry(thread).or_default().clone();
        let _one_at_a_time = gate.lock().await;
        let db = &self.inner.db;
        let Some(th) = db.get_thread(thread).await? else {
            return Ok(0);
        };
        let bot = th.bot_id;
        // a group chat has no memory of its own: its members' Bots remember in their own threads
        let solo = db.get_bot(bot).await?.is_some_and(|b| b.kind != "group");
        if !solo || !self.enabled(bot).await {
            return Ok(0);
        }
        let name = format!("curate:{thread}");
        let from = db.memory_cursor(&name).await?;
        let events = db.thread_range(thread, from + 1, u64::MAX).await?;
        let Some(last) = events.last().map(|e| e.seq) else {
            return Ok(0);
        };
        let talk = conversation(&events);
        if talk.is_empty() {
            db.memory_set_cursor(&name, last).await?;
            return Ok(0);
        }
        let related = self.related(bot, &events).await;
        let input = words::curate_input(&talk, &related);
        // no model, or it failed: nothing is marked as read, the next time takes it in
        let Some(answer) = self
            .inner
            .ask
            .ask(bot, words::CURATE_SYSTEM, &input)
            .await
            .ok()
        else {
            return Ok(0);
        };
        let user_seq = events
            .iter()
            .rfind(|e| e.data.kind == "chat.user")
            .and_then(|e| i64::try_from(e.seq).ok());
        let items = self.apply(bot, thread, user_seq, &parse(&answer)).await;
        db.memory_set_cursor(&name, last).await?;
        if !items.is_empty() {
            self.announce(bot, thread, &items).await?;
        }
        Ok(items.len())
    }

    /// The chunks the model is shown next to the conversation: what the person said, searched.
    async fn related(&self, bot: i64, events: &[Event]) -> String {
        let said: Vec<String> = events
            .iter()
            .filter(|e| e.data.kind == "chat.user")
            .filter_map(text_of)
            .collect();
        let query: String = said.join(" ").chars().take(600).collect();
        let ask = Ask {
            bot: Some(bot),
            limit: RELATED,
            now_ms: now_ms(),
        };
        let found = search(&self.inner.db, self.inner.mem.meaning(), &query, ask)
            .await
            .unwrap_or_default();
        let lines: Vec<String> = found
            .iter()
            .map(|f| {
                let h = &f.hit;
                words::curate_related(h.chunk.note_id, &h.title, h.chunk.id, &h.chunk.body)
            })
            .collect();
        lines.join("\n\n")
    }

    /// Show in the thread what was written, as a margin note (FR-mem-27).
    async fn announce(&self, bot: i64, thread: i64, items: &[Item]) -> crate::notes::Result<()> {
        let mut e = anybot_store::NewEvent::new(
            "memory.noted",
            "bot",
            json!({ "items": items.iter().map(Item::to_json).collect::<Vec<_>>() }).to_string(),
        );
        e.bot_id = Some(bot);
        e.thread_id = Some(thread);
        self.inner.db.append(e).await?;
        Ok(())
    }
}

impl Curator for Curation {
    fn turn_ended(&self, _bot: i64, thread: i64) {
        let n = {
            let mut turns = lock(&self.inner.turns);
            let n = turns.entry(thread).or_insert(0);
            *n += 1;
            *n
        };
        let me = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(me.inner.idle).await;
            if lock(&me.inner.turns).get(&thread) != Some(&n) {
                return;
            }
            if let Err(e) = me.curate_thread(thread).await {
                eprintln!("tidying the memory of thread {thread} failed: {e}");
            }
        });
    }

    fn before_summary(&self, thread: i64) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            if let Err(e) = self.curate_thread(thread).await {
                eprintln!("tidying the memory of thread {thread} failed: {e}");
            }
        })
    }
}
