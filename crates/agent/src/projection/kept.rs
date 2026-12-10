//! The chat view of the threads opened lately, kept: opening one again, or asking how its last
//! turn ended, projects only the events added since (the store says when stored events of the
//! thread changed; then it is projected whole again). Long tool results are kept only as their
//! start, which is all a page of the chat and these questions look at.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use anybot_store::Event;

use super::{Item, Projector};
use crate::agent::Agent;
use crate::error::Result;

/// Threads whose view is kept; the one asked about longest ago goes first.
const THREADS: usize = 16;

#[derive(Debug, Clone)]
pub(super) struct View {
    /// Seq the view starts at: the events before it are not in it.
    from: u64,
    /// The store's count of changes to the thread's stored events when this was made.
    rewrites: i64,
    /// Seq of the newest event pushed (0: none).
    upto: u64,
    pub(super) proj: Projector,
    used: u64,
}

/// The kept views.
#[derive(Debug, Default)]
pub(crate) struct Views {
    kept: Mutex<(HashMap<i64, View>, u64)>,
}

impl Views {
    fn take(&self, thread: i64) -> Option<View> {
        let mut g = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        g.0.remove(&thread)
    }

    fn put(&self, thread: i64, mut v: View) {
        let mut g = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let (map, tick) = &mut *g;
        if map
            .get(&thread)
            .is_some_and(|k| (k.rewrites, k.upto) >= (v.rewrites, v.upto))
        {
            return;
        }
        *tick += 1;
        v.used = *tick;
        map.insert(thread, v);
        while map.len() > THREADS {
            let Some((&old, _)) = map.iter().min_by_key(|(_, k)| k.used) else {
                break;
            };
            map.remove(&old);
        }
    }
}

/// The view of `events` (those of a thread from seq `from` up to some seq, oldest first), long
/// results shortened, made from `kept` when it is a view of a beginning of them.
pub(super) fn view_of(kept: Option<View>, rewrites: i64, from: u64, events: &[Event]) -> View {
    let mut v = kept
        .filter(|k| k.rewrites == rewrites && k.from == from)
        .filter(|k| k.upto == 0 || events.last().is_some_and(|e| e.seq >= k.upto))
        .unwrap_or(View {
            from,
            rewrites,
            upto: 0,
            proj: Projector::default(),
            used: 0,
        });
    let start = events.partition_point(|e| e.seq <= v.upto);
    for e in &events[start..] {
        v.proj.push(e);
        v.upto = e.seq;
    }
    v.proj.shorten_results();
    v
}

impl Agent {
    /// [`super::project`] of the thread's events with `from <= seq <= upto` (to the newest when
    /// `None`), every long tool result shortened to its start as a page of the chat sends it.
    pub(crate) async fn short_view(
        &self,
        thread_id: i64,
        from: u64,
        upto: Option<u64>,
    ) -> Result<Vec<Item>> {
        let log = self.db().thread_log(thread_id).await?;
        let start = log.events.partition_point(|e| e.seq < from);
        let end = upto.map_or(log.events.len(), |u| {
            log.events.partition_point(|e| e.seq <= u)
        });
        let events = &log.events[start..end.max(start)];
        let views = &self.inner.views;
        let v = view_of(views.take(thread_id), log.rewrites, from, events);
        let items = v.proj.clone().finish();
        views.put(thread_id, v);
        Ok(items)
    }
}

impl Agent {
    /// The newest item of the thread's view that `pick` takes, with what a turn's end and a
    /// resume look at (its kind, status, text and error; reactions and memory are not put on).
    pub(crate) async fn newest_item(
        &self,
        thread_id: i64,
        pick: impl Fn(&Item) -> bool,
    ) -> Result<Option<Item>> {
        let log = self.db().thread_log(thread_id).await?;
        let views = &self.inner.views;
        let v = view_of(views.take(thread_id), log.rewrites, 0, &log.events);
        let found = v.proj.items().iter().rfind(|i| pick(i)).cloned();
        views.put(thread_id, v);
        Ok(found)
    }
}
