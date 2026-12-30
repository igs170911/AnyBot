//! Looking back after a job (M4-29, the 「做法→技能提議」 of FR-rule-15): when a turn finished a job
//! of five or more acting steps, the Bot's own model writes down the shortest way that worked as a
//! skill, and it goes into the library at once (the person wants to step in as little as possible;
//! the confirm card of NFR-skill-5 is for skills from outside). The same name makes a new version
//! of a skill the Bot learned before; a skill the person brought is never written over. The margin
//! note says 「learned」 and can take it back (delete it, or go back to the version before).

mod stretch;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anybot_core::TaskAssessment;
use anybot_core::evolution::skill_outcome_of;
use anybot_store::{Db, NewEvent};
use anybot_tools::{Curator, ModelAsk};
use serde_json::{Value, json};

use crate::pack::Incoming;
use crate::{Result, index, pending, save, words};

pub use stretch::{ACTING, MIN_STEPS, Stretch, Verdict, read};

/// How long a conversation must be quiet before the job is looked back at (a correction right
/// after the answer is part of the job).
pub const IDLE: Duration = Duration::from_secs(30);

struct Inner {
    db: Db,
    ask: Arc<dyn ModelAsk>,
    idle: Duration,
    /// How many turns of each thread ended; a waiting look runs only if no newer turn ended.
    turns: Mutex<HashMap<i64, u64>>,
}

/// Looks back at finished jobs and offers what worked as a skill.
#[derive(Clone)]
pub struct Learner {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for Learner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Learner")
    }
}

/// A draft the model wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// The skill's name; an existing one is updated.
    pub name: String,
    /// One sentence: where and when.
    pub description: String,
    /// The steps and the traps, Markdown.
    pub instructions: String,
    /// What was learned, for the card.
    pub why: String,
}

fn field(v: &Value, key: &str) -> Option<String> {
    let s = v.get(key)?.as_str()?.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

/// The draft in the model's answer; `None` when it said there is nothing to keep or wrote no JSON.
pub fn parse(answer: &str) -> Option<Draft> {
    let from = answer.find('{')?;
    let to = answer.rfind('}')?;
    let v: Value = serde_json::from_str(answer.get(from..=to)?).ok()?;
    if v.get("skip").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    Some(Draft {
        name: field(&v, "name")?,
        description: field(&v, "description")?,
        instructions: field(&v, "instructions")?,
        why: field(&v, "why").unwrap_or_default(),
    })
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Learner {
    /// Looking back for the skills in `db`; `ask` talks to a Bot's own model.
    pub fn new(db: Db, ask: Arc<dyn ModelAsk>) -> Self {
        Self {
            inner: Arc::new(Inner {
                db,
                ask,
                idle: IDLE,
                turns: Mutex::new(HashMap::new()),
            }),
        }
    }

    /// Wait this long instead of [`IDLE`] (tests).
    #[must_use]
    pub fn with_idle(self, idle: Duration) -> Self {
        let i = &self.inner;
        Self {
            inner: Arc::new(Inner {
                db: i.db.clone(),
                ask: i.ask.clone(),
                idle,
                turns: Mutex::new(HashMap::new()),
            }),
        }
    }

    /// Deterministically settle `skill_uses.outcome` for the latest finished turn of `thread`
    /// (`INV-evo-3`). Runs immediately on `turn_ended` without waiting for `idle`.
    pub async fn settle_last_turn(&self, thread: i64) -> Result<usize> {
        let ended = self
            .inner
            .db
            .thread_events_of_kind(thread, "turn.ended", 0, u64::MAX)
            .await?;
        let Some(last) = ended.last() else {
            return Ok(0);
        };
        let Some(turn_id) = last.data.turn_id else {
            return Ok(0);
        };
        let b: Value = serde_json::from_str(&last.data.body).unwrap_or(Value::Null);
        let reason = b.get("reason").and_then(Value::as_str).unwrap_or("");
        let assessment = b
            .get("assessment")
            .and_then(Value::as_str)
            .and_then(TaskAssessment::parse);
        let outcome = skill_outcome_of(reason, assessment);
        Ok(self
            .inner
            .db
            .skill_settle_turn(thread, turn_id, outcome)
            .await?)
    }

    /// Look back at `thread` now. Returns the skill it learned (installed immediately), if any.
    /// Proposals for non-Bot skills are staged as pending confirmation cards and return `Ok(None)`.
    pub async fn look_back(&self, thread: i64) -> Result<Option<i64>> {
        let db = &self.inner.db;
        let Some(th) = db.get_thread(thread).await? else {
            return Ok(None);
        };
        let bot = th.bot_id;
        // a group's members learn in their own threads
        if !db.get_bot(bot).await?.is_some_and(|b| b.kind != "group") {
            return Ok(None);
        }
        let cursor = format!("learn:{thread}");
        let from = db.memory_cursor(&cursor).await?;
        let events = db.thread_range(thread, from + 1, u64::MAX).await?;
        let Some(last) = events.last().map(|e| e.seq) else {
            return Ok(None);
        };
        let stretch = read(&events);
        match stretch.verdict() {
            Verdict::Wait => return Ok(None),
            Verdict::Drop => {
                db.memory_set_cursor(&cursor, last).await?;
                return Ok(None);
            }
            Verdict::Learn => {}
        }
        let input = self.input(bot, &stretch).await;
        // no model, or it failed: the stretch stays and the next look takes it in
        let Ok(answer) = self.inner.ask.ask(bot, words::LEARN_SYSTEM, &input).await else {
            return Ok(None);
        };
        db.memory_set_cursor(&cursor, last).await?;
        let Some(draft) = parse(&answer) else {
            return Ok(None);
        };
        let before = db.skill_by_name(&draft.name).await?;
        let md = save::skill_md(&draft.name, &draft.description, &draft.instructions);
        let files = vec![Incoming::new("SKILL.md", md)];
        let pending_id = pending::stage(db, "bot", &bot.to_string(), None, files).await?;
        if let Some(existing) = before.as_ref().filter(|s| s.source != "bot") {
            // Non-Bot skills are never overwritten automatically: offer a pending confirm card.
            self.announce_proposal(bot, thread, pending_id, existing.version, &draft)
                .await?;
            return Ok(None);
        }
        let Some(done) = pending::install(db, pending_id).await? else {
            return Ok(None);
        };
        let was = before.map(|s| s.version);
        self.announce(bot, thread, &done, was, &draft).await?;
        Ok(Some(done.skill_id))
    }

    /// What the model is shown: the stretch, the skills the Bot knows, and the full text of the
    /// ones that may be this same job (read in it, or naming a site it went to).
    async fn input(&self, bot: i64, s: &Stretch) -> String {
        let known = index::offered(&self.inner.db, bot).await;
        let near = index::near(&self.inner.db, &known, &s.hosts(), &s.used).await;
        words::learn_input(
            &s.talk_text(),
            &s.steps_text(),
            &index::index_of(&known),
            &near,
            s.is_repair(),
        )
    }

    /// Say in the chat that a repair proposal waits for confirmation (for non-Bot skills).
    async fn announce_proposal(
        &self,
        bot: i64,
        thread: i64,
        pending_id: i64,
        before: i64,
        d: &Draft,
    ) -> Result<()> {
        let item = json!({
            "note_id": pending_id, "title": d.name, "action": "skill_propose",
            "version": before + 1, "before": before, "text": d.why,
        });
        let mut e = NewEvent::new(
            "memory.noted",
            "bot",
            json!({ "items": [item] }).to_string(),
        );
        e.bot_id = Some(bot);
        e.thread_id = Some(thread);
        self.inner.db.append(e).await?;
        Ok(())
    }

    /// Say in the chat what was learned, as a margin note: the skill, its new version and the
    /// one before (what 「not this」 goes back to; none for a new skill).
    async fn announce(
        &self,
        bot: i64,
        thread: i64,
        done: &pending::Installed,
        before: Option<i64>,
        d: &Draft,
    ) -> Result<()> {
        let item = json!({
            "note_id": done.skill_id, "title": d.name, "action": "skill",
            "version": done.version, "before": before, "text": d.why,
        });
        let mut e = NewEvent::new(
            "memory.noted",
            "bot",
            json!({ "items": [item] }).to_string(),
        );
        e.bot_id = Some(bot);
        e.thread_id = Some(thread);
        self.inner.db.append(e).await?;
        Ok(())
    }
}

impl Curator for Learner {
    fn turn_ended(&self, _bot: i64, thread: i64) {
        let n = {
            let mut turns = lock(&self.inner.turns);
            let n = turns.entry(thread).or_insert(0);
            *n += 1;
            *n
        };
        let settle = self.clone();
        tokio::spawn(async move {
            if let Err(e) = settle.settle_last_turn(thread).await {
                eprintln!("settling skill uses for thread {thread} failed: {e}");
            }
        });
        let me = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(me.inner.idle).await;
            if lock(&me.inner.turns).get(&thread) != Some(&n) {
                return;
            }
            if let Err(e) = me.look_back(thread).await {
                eprintln!("looking back at thread {thread} failed: {e}");
            }
        });
    }
}
