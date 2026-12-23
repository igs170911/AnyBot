//! What each Bot's conversations need from the person: the dot beside a Bot, and the
//! conversation that dot is about.

use rusqlite::params;

use crate::Db;
use crate::error::Result;

/// Why a conversation stands out, strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreadNeed {
    /// A card (approval, question, step limit, stuck) waits for the person.
    Waiting,
    /// The last thing asked did not get done, and this device has not looked at it.
    Failed,
    /// A reply this device has not read.
    Unread,
    /// Being worked on now.
    Running,
}

impl ThreadNeed {
    /// Its name in the API.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Failed => "failed",
            Self::Unread => "unread",
            Self::Running => "running",
        }
    }
}

/// The conversation a Bot's dot is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BotState {
    /// The Bot.
    pub bot_id: i64,
    /// Its conversation.
    pub thread_id: i64,
    /// Why that one.
    pub need: ThreadNeed,
}

/// How far device `?1` has read thread `t`: its floor (what was there when it logged in)
/// or its mark for the thread, whichever is later.
pub(super) const READ_TO: &str = "MAX(
    COALESCE((SELECT d.read_floor_seq FROM devices d WHERE d.id = ?1), 0),
    COALESCE((SELECT r.last_read_seq FROM thread_reads r
              WHERE r.device_id = ?1 AND r.thread_id = t.id), 0))";

/// Whether the newest task of thread `t` failed (or was cut off) after what device `?1` read.
pub(super) fn failed_sql() -> String {
    format!(
        "EXISTS(SELECT 1 FROM tasks k
            WHERE k.id = (SELECT MAX(id) FROM tasks WHERE thread_id = t.id)
              AND k.status IN ('failed', 'interrupted')
              AND EXISTS(SELECT 1 FROM events e WHERE e.thread_id = t.id
                         AND e.kind = 'turn.ended' AND e.seq > k.id AND e.seq > {READ_TO}))"
    )
}

/// Whether thread `t` has a reply device `?1` has not read.
pub(super) fn unread_sql() -> String {
    format!(
        "EXISTS(SELECT 1 FROM events e
            WHERE e.thread_id = t.id AND e.kind = 'text.done' AND e.seq > {READ_TO})"
    )
}

impl Db {
    /// For every Bot with something going on, the one conversation that needs the person most
    /// ([`ThreadNeed`] order, then the one asked last). Deleted conversations never count, and
    /// archived ones neither (nothing runs in them).
    pub async fn bot_states(&self, device: &str) -> Result<Vec<BotState>> {
        let device = device.to_owned();
        let mut rows = self
            .read(move |conn| {
                let mut stmt = conn.prepare_cached(&format!(
                    "SELECT t.bot_id, t.id, COALESCE(k.id, 0), COALESCE(k.status, ''), {}, {}
                     FROM threads t
                     LEFT JOIN tasks k ON k.id = (SELECT MAX(id) FROM tasks WHERE thread_id = t.id)
                     WHERE t.deleted_ms IS NULL AND t.archived_ms IS NULL",
                    failed_sql(),
                    unread_sql(),
                ))?;
                let rows = stmt.query_map(params![device], |r| {
                    let status: String = r.get(3)?;
                    let need = match status.as_str() {
                        "waiting" => Some(ThreadNeed::Waiting),
                        _ if r.get(4)? => Some(ThreadNeed::Failed),
                        _ if r.get(5)? => Some(ThreadNeed::Unread),
                        "running" => Some(ThreadNeed::Running),
                        _ => None,
                    };
                    let (bot_id, thread_id, asked): (i64, i64, i64) =
                        (r.get(0)?, r.get(1)?, r.get(2)?);
                    Ok(need.map(|need| {
                        let state = BotState {
                            bot_id,
                            thread_id,
                            need,
                        };
                        (state, asked)
                    }))
                })?;
                Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
            })
            .await?
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        rows.sort_by_key(|(s, asked)| (s.bot_id, s.need, -asked, -s.thread_id));
        rows.dedup_by_key(|(s, _)| s.bot_id);
        Ok(rows.into_iter().map(|(s, _)| s).collect())
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;

    use super::{BotState, ThreadNeed};
    use crate::test_support::temp_dir;
    use crate::{Db, NewBot, NewEvent};

    async fn bot(db: &Db) -> i64 {
        let b = NewBot {
            name: "甲".to_owned(),
            description: String::new(),
            instructions: String::new(),
            face: anybot_core::face_from_name("甲"),
            pinned: false,
            sort: None,
            group_id: None,
        };
        db.create_bot(b).await.unwrap().id
    }

    async fn ev(db: &Db, bot: i64, thread: i64, kind: &str, body: serde_json::Value) -> u64 {
        let mut e = NewEvent::new(kind, "bot", body.to_string());
        e.bot_id = Some(bot);
        e.thread_id = Some(thread);
        e.turn_id = Some(1);
        db.append(e).await.unwrap()
    }

    /// What a conversation went through last.
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Was {
        Waiting,
        Running,
        Failed,
        Done,
        SeenFailed,
        SeenDone,
        Stopped,
    }

    async fn play(db: &Db, bot: i64, thread: i64, was: Was) {
        ev(db, bot, thread, "chat.user", json!({ "text": "做" })).await;
        ev(db, bot, thread, "turn.started", json!({})).await;
        let end = |reason: &str| json!({ "reason": reason });
        let last = match was {
            Was::Waiting => ev(db, bot, thread, "loop.paused", json!({ "id": "x" })).await,
            Was::Running => return,
            Was::Failed | Was::SeenFailed => ev(db, bot, thread, "turn.ended", end("failed")).await,
            Was::Stopped => ev(db, bot, thread, "turn.ended", end("stopped")).await,
            Was::Done | Was::SeenDone => {
                ev(db, bot, thread, "text.done", json!({ "text": "好" })).await;
                ev(db, bot, thread, "turn.ended", end("done")).await
            }
        };
        if matches!(was, Was::SeenFailed | Was::SeenDone) {
            db.mark_read("me", thread, last).await.unwrap();
        }
    }

    fn need(was: Was) -> Option<ThreadNeed> {
        match was {
            Was::Waiting => Some(ThreadNeed::Waiting),
            Was::Failed => Some(ThreadNeed::Failed),
            Was::Done => Some(ThreadNeed::Unread),
            Was::Running => Some(ThreadNeed::Running),
            Was::SeenFailed | Was::SeenDone | Was::Stopped => None,
        }
    }

    fn was() -> impl Strategy<Value = Was> {
        prop_oneof![
            Just(Was::Waiting),
            Just(Was::Running),
            Just(Was::Failed),
            Just(Was::Done),
            Just(Was::SeenFailed),
            Just(Was::SeenDone),
            Just(Was::Stopped),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]
        // INV-bot-1
        #[test]
        fn a_bot_points_at_the_conversation_its_dot_is_about(
            all in proptest::collection::vec((was(), any::<bool>()), 1..6),
        ) {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            rt.block_on(async {
                let db = Db::open(&temp_dir("bot-states")).unwrap();
                let b = bot(&db).await;
                let mut live: Vec<(ThreadNeed, i64)> = Vec::new();
                for (was, gone) in &all {
                    let t = db.create_thread(b).await.unwrap().unwrap().id;
                    play(&db, b, t, *was).await;
                    if *gone {
                        db.delete_thread(t).await.unwrap();
                    } else if let Some(n) = need(*was) {
                        live.push((n, t));
                    }
                }
                // the strongest need, and of those the conversation asked last
                live.sort_by_key(|(n, t)| (*n, -*t));
                let want: Vec<BotState> = live
                    .first()
                    .map(|&(need, thread_id)| BotState { bot_id: b, thread_id, need })
                    .into_iter()
                    .collect();
                prop_assert_eq!(db.bot_states("me").await.unwrap(), want);
                Ok(())
            })?;
        }
    }

    #[tokio::test]
    async fn a_failure_counts_until_it_is_seen_or_asked_again() {
        let db = Db::open(&temp_dir("bot-states-failed")).unwrap();
        let b = bot(&db).await;
        let t = db.create_thread(b).await.unwrap().unwrap().id;
        play(&db, b, t, Was::Failed).await;
        assert_eq!(
            db.bot_states("me").await.unwrap()[0].need,
            ThreadNeed::Failed
        );
        play(&db, b, t, Was::Running).await;
        assert_eq!(
            db.bot_states("me").await.unwrap()[0].need,
            ThreadNeed::Running
        );
        play(&db, b, t, Was::SeenFailed).await;
        assert!(db.bot_states("me").await.unwrap().is_empty());
        // another device has not seen it
        assert_eq!(
            db.bot_states("tv").await.unwrap()[0].need,
            ThreadNeed::Failed
        );
    }
}
