//! What a conversation did to its project (「寫程式」): the project is kept as it was before and
//! after every turn, so the changes can be read together and put back, those made by a command too.

mod changes;
mod error;
mod git;
mod marks;
mod review;
mod rewind;

#[cfg(test)]
mod prop_tests;
#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use anybot_store::{Db, Event, NewEvent};
use anybot_tools::{BoxFuture, Curator};
use serde_json::{Value, json};

pub use changes::{Changed, Changes};
pub use error::KeepError;
use git::Store;
use marks::{Mark, body, marks, text};
pub use review::ReviewMark;

/// Events a project's history is read from.
const KEPT: &str = "project.kept";
const RESTORED: &str = "project.restored";
/// Paths an event names, at most.
const NAMED: usize = 200;

/// Which changes of a conversation to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Since {
    /// Since the conversation started.
    Start,
    /// Since its last turn started.
    LastTurn,
}

/// What going back would do, or did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rewound {
    /// The files put back.
    pub files: Vec<String>,
    /// The files that were changed outside the conversation's turns (by the person) and stay as they are.
    pub yours: Vec<String>,
    /// The event that says so, to undo it by; none when nothing changed.
    pub event: Option<u64>,
}

type Lock = Arc<tokio::sync::Mutex<()>>;

/// The kept projects of all conversations.
#[derive(Clone)]
pub struct Keeper {
    db: Db,
    base: PathBuf,
    locks: Arc<Mutex<HashMap<PathBuf, Lock>>>,
    /// The snapshots of an end still being made, by conversation: what comes next waits for it.
    ends: Arc<Mutex<HashMap<i64, tokio::task::JoinHandle<()>>>>,
}

impl std::fmt::Debug for Keeper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Keeper")
    }
}

impl Keeper {
    /// The keeper of the projects of `db`'s conversations; what it keeps is beside `db`.
    pub fn new(db: Db) -> Self {
        let base = anybot_tools::paths::data_dir(&db).join("project-history");
        Self {
            db,
            base,
            locks: Arc::default(),
            ends: Arc::default(),
        }
    }

    async fn store(&self, thread: i64) -> Result<Store, KeepError> {
        let dir = anybot_tools::paths::project_dir(&self.db, Some(thread)).await;
        let dir = dir.filter(|d| d.is_dir()).ok_or(KeepError::NoProject)?;
        Ok(Store::of(&self.base, &dir).await)
    }

    /// One at a time in a store: whoever holds this may use its index and the project's files.
    async fn hold(&self, store: &Store) -> tokio::sync::OwnedMutexGuard<()> {
        let lock = {
            let mut all = self.locks.lock().unwrap_or_else(PoisonError::into_inner);
            all.entry(store.dir().to_path_buf()).or_default().clone()
        };
        lock.lock_owned().await
    }

    /// Wait for the snapshot of the end of the last turn, or what happened after it would count as the turn's.
    async fn settled(&self, thread: i64) {
        let end = {
            let mut all = self.ends.lock().unwrap_or_else(PoisonError::into_inner);
            all.remove(&thread)
        };
        if let Some(end) = end {
            let _ = end.await;
        }
    }

    async fn write(&self, thread: i64, kind: &str, body: Value) -> Result<u64, KeepError> {
        let mut e = NewEvent::new(kind, "system", body.to_string());
        e.thread_id = Some(thread);
        e.bot_id = self.db.get_thread(thread).await?.map(|t| t.bot_id);
        Ok(self.db.append(e).await?)
    }

    /// Everything the log says of the project, oldest first.
    async fn log(&self, thread: i64) -> Result<Vec<Event>, KeepError> {
        let mut all = Vec::new();
        for kind in [KEPT, RESTORED] {
            all.extend(
                self.db
                    .thread_events_of_kind(thread, kind, 0, u64::MAX)
                    .await?,
            );
        }
        all.sort_by_key(|e| e.seq);
        Ok(all)
    }

    /// Keep the project as it is at the `start` or the `end` of a turn. Not being able to is
    /// written down too: a later look must not take another turn's snapshot for this one's.
    async fn keep(&self, thread: i64, at: &str) {
        let Ok(store) = self.store(thread).await else {
            return;
        };
        let held = self.hold(&store).await;
        let mut said = json!({ "at": at, "tree": null });
        match store.take(true).await {
            Ok(k) => {
                said["tree"] = json!(k.tree);
                if !k.skipped.is_empty() {
                    said["skipped"] = json!(k.skipped.iter().take(NAMED).collect::<Vec<_>>());
                }
            }
            Err(e) => {
                said["why"] = json!(e.code());
                eprintln!("project snapshot: {} {}", e.code(), e.why());
            }
        }
        if let Err(e) = self.write(thread, KEPT, said).await {
            eprintln!("project snapshot: {}", e.why());
        }
        let tidied = store.tidy().await.unwrap_or(false);
        drop(held);
        if tidied {
            tokio::spawn(async move { store.pack().await });
        }
    }

    /// What changed in the project since the conversation, or its last turn, started.
    pub async fn changes(&self, thread: i64, since: Since) -> Result<Changes, KeepError> {
        let store = self.store(thread).await?;
        self.settled(thread).await;
        let log = self.log(thread).await?;
        let mut starts = log
            .iter()
            .filter(|e| e.data.kind == KEPT)
            .map(body)
            .filter(|b| text(b, "at").as_deref() == Some("start"));
        let from = match since {
            // a first turn that could not be kept has nothing to compare with
            Since::Start => starts.find_map(|b| text(&b, "tree")),
            Since::LastTurn => starts.next_back().and_then(|b| text(&b, "tree")),
        };
        let Some(from) = from else {
            return Err(self.why_none(&log));
        };
        let _held = self.hold(&store).await;
        if !store.has(&from).await {
            return Err(KeepError::NotKept);
        }
        let now = store.take(false).await?.tree;
        changes::read(&store, &from, &now).await
    }

    /// Why there is no snapshot to compare with: what the last try said.
    fn why_none(&self, log: &[Event]) -> KeepError {
        match log.last().and_then(|e| text(&body(e), "why")).as_deref() {
            Some("project_no_git") => KeepError::NoGit,
            Some("project_too_big") => KeepError::TooBig,
            _ => KeepError::NotKept,
        }
    }

    /// The snapshot of just before the person's message `seq` was worked on.
    async fn before(&self, thread: i64, seq: u64, log: &[Event]) -> Result<String, KeepError> {
        // said while a turn worked: there is no moment before it, only the middle of that turn
        let said = self
            .db
            .thread_events_of_kind(thread, "chat.user", seq, seq)
            .await?;
        if !said.iter().any(|e| body(e)["interjected"] != json!(true)) {
            return Err(KeepError::NotKept);
        }
        let began = self
            .db
            .thread_events_of_kind(thread, "turn.started", 0, u64::MAX)
            .await?
            .into_iter()
            .find(|e| e.seq > seq)
            .map_or(u64::MAX, |e| e.seq);
        log.iter()
            .filter(|e| e.seq > seq && e.data.kind == KEPT)
            .find(|e| text(&body(e), "at").as_deref() == Some("start"))
            .filter(|e| e.seq < began)
            .and_then(|e| text(&body(e), "tree"))
            .ok_or(KeepError::NotKept)
    }

    /// The paths that changed while no turn of the conversation ran, from the first of `marks` to `now`.
    async fn yours(
        store: &Store,
        marks: &[Mark],
        now: &str,
    ) -> Result<BTreeSet<String>, KeepError> {
        let mut out = BTreeSet::new();
        let mut last: Option<&str> = None;
        let end = Mark {
            tree: Some(now.to_owned()),
            outside: true,
        };
        for m in marks.iter().chain([&end]) {
            let Some(tree) = m.tree.as_deref() else {
                continue;
            };
            if let Some(from) = last.filter(|f| m.outside && *f != tree) {
                for r in changes::between(store, from, tree, false).await? {
                    out.insert(store.short(&r.path).to_owned());
                }
            }
            last = Some(tree);
        }
        Ok(out)
    }

    /// Put the project's files back to how they were before the message `seq`. What the person
    /// changed themself stays, except the paths in `also`. With `ask`, nothing is done yet: only
    /// what would be.
    pub async fn rewind(
        &self,
        thread: i64,
        seq: u64,
        also: &BTreeSet<String>,
        ask: bool,
    ) -> Result<Rewound, KeepError> {
        let store = self.store(thread).await?;
        self.settled(thread).await;
        let _held = self.hold(&store).await;
        let log = self.log(thread).await?;
        let then = self.before(thread, seq, &log).await?;
        if !store.has(&then).await {
            return Err(KeepError::NotKept);
        }
        let now = store.take(!ask).await?.tree;
        let mine = Self::yours(&store, &marks(&log, seq), &now).await?;
        if ask {
            let mut out = Rewound::default();
            for r in changes::between(&store, &now, &then, false).await? {
                let path = store.short(&r.path).to_owned();
                if mine.contains(&path) {
                    out.yours.push(path);
                } else {
                    out.files.push(path);
                }
            }
            return Ok(out);
        }
        let leave = mine.difference(also).cloned().collect();
        self.put_back(
            thread,
            &store,
            (&now, &then),
            &leave,
            json!({ "to_seq": seq }),
        )
        .await
    }

    /// Undo the [`Self::rewind`] that `event` tells of. Files changed since stay as they are.
    pub async fn undo(&self, thread: i64, event: u64) -> Result<Rewound, KeepError> {
        let store = self.store(thread).await?;
        let _held = self.hold(&store).await;
        let log = self.log(thread).await?;
        // after another turn it is that turn's work that would be lost
        let last = log
            .last()
            .filter(|e| e.seq == event && e.data.kind == RESTORED)
            .map(body)
            .ok_or(KeepError::NotKept)?;
        let (Some(then), Some(made)) = (text(&last, "before"), text(&last, "after")) else {
            return Err(KeepError::NotKept);
        };
        let now = store.take(true).await?.tree;
        let leave = changes::between(&store, &made, &now, false)
            .await?
            .iter()
            .map(|r| store.short(&r.path).to_owned())
            .collect();
        self.put_back(
            thread,
            &store,
            (&now, &then),
            &leave,
            json!({ "undoes": event }),
        )
        .await
    }

    async fn put_back(
        &self,
        thread: i64,
        store: &Store,
        (now, then): (&str, &str),
        leave: &BTreeSet<String>,
        mut said: Value,
    ) -> Result<Rewound, KeepError> {
        let done = rewind::back(store, now, then, leave).await?;
        let mut out = Rewound {
            files: done.files,
            yours: done.left,
            event: None,
        };
        if out.files.is_empty() {
            return Ok(out);
        }
        said["before"] = json!(now);
        said["after"] = json!(done.after);
        said["count"] = json!(out.files.len());
        said["files"] = json!(out.files.iter().take(NAMED).collect::<Vec<_>>());
        out.event = Some(self.write(thread, RESTORED, said).await?);
        Ok(out)
    }
}

impl Curator for Keeper {
    fn turn_starts(&self, thread: i64) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            self.settled(thread).await;
            self.keep(thread, "start").await;
        })
    }

    fn turn_ended(&self, _bot: i64, thread: i64) {
        let me = self.clone();
        let end = tokio::spawn(async move { me.keep(thread, "end").await });
        let mut all = self.ends.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|_, e| !e.is_finished());
        all.insert(thread, end);
    }
}
