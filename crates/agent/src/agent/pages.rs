//! Reading a thread in pages of messages for the chat view.

use anybot_store::Event;
use serde::Serialize;

use super::Agent;
use crate::error::Result;
use crate::manage::ForkInfo;
use crate::projection::{Item, QueuedItem, Status, project, queue_of};

/// One page of a thread for the chat view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct MessagesPage {
    /// Conversation items, oldest first.
    pub items: Vec<Item>,
    /// Messages waiting for the running turn to end.
    pub queue: Vec<QueuedItem>,
    /// Whether a turn is running now.
    pub running: bool,
    /// Whether a message waits for a free slot of the Bot.
    pub queued: bool,
    /// Whether older items exist.
    pub has_more: bool,
    /// Pass as `before` to get the next older page.
    pub next_before: Option<u64>,
    /// Seq up to which the page is complete; live events after it are new.
    pub last_seq: u64,
    /// Messages copied from the thread this one was forked from; only
    /// sent with the oldest page.
    pub inherited: Vec<Item>,
    /// Where the thread was forked from, if it was.
    pub forked_from: Option<ForkInfo>,
    /// How far the asking device had read before this page (0 when the
    /// caller did not say which device); the server fills it in.
    pub read_seq: u64,
    /// The thread's latest work notes (the plan or goal it follows); only
    /// sent with the newest page.
    pub work_notes: Option<String>,
}

impl Agent {
    /// A page of the thread, ending before `before` (newest if `None`).
    /// Pages are cut at message boundaries; items are oldest first.
    pub async fn messages(
        &self,
        thread_id: i64,
        before: Option<u64>,
        limit: u32,
    ) -> Result<MessagesPage> {
        let thread = self.thread(thread_id).await?;
        // Sampled before the events are read: a runner is unregistered only
        // after its `turn.ended` is stored, so `running == false` here means
        // the events read below are complete. Sampling it afterwards could
        // pair a page that ends mid-turn with an already idle thread.
        let running = self.is_running(thread_id);
        let queued = self.is_waiting(thread_id);
        let db = self.db();
        let upto = db.thread_last_seq(thread_id).await?;
        let before = before.map_or(upto + 1, |b| b.min(upto + 1));
        // The page holds the newest `limit` messages (not events) before `before`.
        let limit = limit.max(1);
        let starts = db
            .thread_message_starts(thread_id, before, limit + 1)
            .await?;
        let keep = limit as usize;
        let (floor, has_more) = match starts.get(keep - 1) {
            Some(f) if starts.len() > keep => (*f, true),
            _ => (0, false),
        };
        let next_before = has_more.then_some(floor);
        let newest = before == upto + 1;
        // the newest page: the kept view of it, unless a turn runs (its pieces of text are not
        // in the view)
        let kept = if newest {
            Some(self.short_view(thread_id, floor, Some(upto)).await?)
                .filter(|items| !items.iter().any(turn_runs))
        } else {
            None
        };
        let items = match kept {
            Some(items) => items,
            None => self.page_items(thread_id, floor, before, upto).await?,
        };
        let inter: Vec<Event> = db
            .thread_interjections(thread_id)
            .await?
            .into_iter()
            .filter(|e| e.seq <= upto)
            .collect();
        let (mut inherited, forked_from) = if has_more {
            (Vec::new(), None)
        } else {
            self.inherited(&thread).await?
        };
        inherited.iter_mut().for_each(Item::shorten_results);
        let work_notes = if newest {
            self.work_notes(thread_id).await?
        } else {
            None
        };
        Ok(MessagesPage {
            inherited,
            forked_from,
            items,
            queue: queue_of(&inter),
            running,
            queued,
            has_more,
            next_before,
            last_seq: upto,
            read_seq: 0,
            work_notes,
        })
    }

    /// The items of the page `floor <= seq < before` read from the file and projected.
    async fn page_items(
        &self,
        thread_id: i64,
        floor: u64,
        before: u64,
        upto: u64,
    ) -> Result<Vec<Item>> {
        let db = self.db();
        let mut all = db.thread_range(thread_id, floor, before).await?;
        // Reactions made after the page's end still belong to its answers.
        all.extend(
            db.thread_events_of_kind(thread_id, "chat.reaction", before, upto)
                .await?,
        );
        let running_turns: Vec<i64> = project(&all)
            .iter()
            .filter(|i| turn_runs(i))
            .filter_map(|i| match i {
                Item::Bot { turn_id, .. } => Some(*turn_id),
                _ => None,
            })
            .collect();
        for turn in running_turns {
            all.extend(db.turn_deltas(thread_id, turn, upto).await?);
        }
        // in the order they were written: pieces put after the whole text would say it twice
        all.sort_by_key(|e| e.seq);
        // long tool results are read when a step is opened, not with every page
        let mut items = project(&all);
        items.iter_mut().for_each(Item::shorten_results);
        Ok(items)
    }
}

fn turn_runs(i: &Item) -> bool {
    matches!(
        i,
        Item::Bot {
            status: Status::Running,
            ..
        }
    )
}
