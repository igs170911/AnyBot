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

    /// Look back at `thread` now. Returns the skill it learned, if any.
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
        if before.as_ref().is_some_and(|s| s.source != "bot") {
            return Ok(None);
        }
        let md = save::skill_md(&draft.name, &draft.description, &draft.instructions);
        let files = vec![Incoming::new("SKILL.md", md)];
        // checked like any other skill, then put in the library without a card
        let id = pending::stage(db, "bot", &bot.to_string(), None, files).await?;
        let Some(done) = pending::install(db, id).await? else {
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
        let hosts = s.hosts();
        let mut near = Vec::new();
        for k in &known {
            let site = hosts
                .iter()
                .any(|h| k.description.contains(h.as_str()) || k.name.contains(h.as_str()));
            if !(site || s.used.iter().any(|u| u.eq_ignore_ascii_case(&k.name))) {
                continue;
            }
            if let Ok(Some(f)) = self.inner.db.skill_file(k.id, "SKILL.md").await {
                near.push(words::learn_near(
                    &k.name,
                    &String::from_utf8_lossy(&f.content),
                ));
            }
        }
        words::learn_input(
            &s.talk_text(),
            &s.steps_text(),
            &index::index_of(&known),
            &near.join("\n\n"),
        )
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
