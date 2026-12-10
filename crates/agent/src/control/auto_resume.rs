//! After a restart, the work that was running goes on by itself (#561): the old AnyBot kept a Bot
//! working until it was done; a restart or a crash must not leave it waiting for 「繼續」.
//! A conversation that was cut off three times in a row is left for the person (a crash loop).

use anybot_store::Event;
use serde_json::Value;

use crate::agent::Agent;
use crate::error::Result;

/// How old a cut-off turn may be and still go on by itself.
pub const RESUME_WITHIN_MS: i64 = 24 * 3600 * 1000;
/// Cut-offs in a row after which it stops going on by itself.
const CUTS_IN_A_ROW: usize = 3;

/// How many of the newest turn ends were cut-offs, in a row.
fn cuts_in_a_row(ends: &[Event]) -> usize {
    ends.iter()
        .rev()
        .take_while(|e| {
            serde_json::from_str::<Value>(&e.data.body)
                .ok()
                .and_then(|b| {
                    b.get("error_kind")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
                .is_some_and(|k| k == "interrupted")
        })
        .count()
}

impl Agent {
    /// Keep the turns a stop cut off open until [`Agent::resume_interrupted`] has run: the page that opens a
    /// conversation at once after a restart must not close the turn the resume goes on with.
    pub fn hold_cut_off_work(&self) {
        self.inner
            .holding
            .store(true, std::sync::atomic::Ordering::Release);
    }

    /// Go on with every turn that a stop cut off since `since_ms`; the conversations that went on.
    pub async fn resume_interrupted(&self, since_ms: i64) -> Result<Vec<i64>> {
        let went = self.resume_each(since_ms).await;
        self.inner
            .holding
            .store(false, std::sync::atomic::Ordering::Release);
        went
    }

    async fn resume_each(&self, since_ms: i64) -> Result<Vec<i64>> {
        let mut went_on = Vec::new();
        for id in self.db().open_turn_threads(since_ms).await? {
            // the turn that was cut off is closed first; it counts as one more cut
            let ends_before = self
                .db()
                .thread_events_of_kind(id, "turn.ended", 0, u64::MAX)
                .await?;
            if cuts_in_a_row(&ends_before) + 1 >= CUTS_IN_A_ROW {
                if let Ok(thread) = self.thread(id).await {
                    let l = self.lock_of(id);
                    let _g = l.lock().await;
                    self.recover(&thread).await?;
                }
                continue;
            }
            if self.resume(id).await.is_ok() {
                went_on.push(id);
            }
        }
        Ok(went_on)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anybot_store::NewEvent;

    fn end(kind: &str) -> Event {
        Event {
            seq: 0,
            at_ms: 0,
            data: NewEvent::new(
                "turn.ended",
                "bot",
                serde_json::json!({ "error_kind": kind }).to_string(),
            ),
        }
    }

    // FR-loop-17
    #[test]
    fn only_the_newest_cut_offs_in_a_row_count() {
        assert_eq!(cuts_in_a_row(&[]), 0);
        let ends = [
            end("interrupted"),
            end(""),
            end("interrupted"),
            end("interrupted"),
        ];
        assert_eq!(cuts_in_a_row(&ends), 2);
        assert_eq!(cuts_in_a_row(&ends[..2]), 0);
    }

    /// A turn the server never finished (started, a step, no end) in a conversation of its own.
    async fn cut_off(l: &crate::test_support::lp::L, ends: &[&str]) {
        use crate::test_support::ev;
        let said = ev(
            l.thread,
            None,
            "chat.user",
            &serde_json::json!({ "text": "做" }),
        );
        l.db.append(said).await.unwrap();
        for (i, kind) in ends.iter().enumerate() {
            let turn = Some(i64::try_from(i).unwrap() + 1);
            l.db.append(ev(l.thread, turn, "turn.started", &serde_json::json!({})))
                .await
                .unwrap();
            let body = serde_json::json!({ "reason": "interrupted", "error_kind": kind });
            l.db.append(ev(l.thread, turn, "turn.ended", &body))
                .await
                .unwrap();
        }
        let turn = Some(i64::try_from(ends.len()).unwrap() + 1);
        let mut started = ev(l.thread, turn, "turn.started", &serde_json::json!({}));
        started.bot_id = Some(l.bot);
        l.db.append(started).await.unwrap();
        l.db.append(ev(l.thread, turn, "step.model", &serde_json::json!({})))
            .await
            .unwrap();
    }

    fn plain(_: &anybot_provider::Request) -> crate::test_support::scripted::Reply {
        crate::test_support::scripted::Reply::text("做好了")
    }

    // FR-loop-17
    #[tokio::test]
    async fn a_cut_off_turn_goes_on_by_itself_after_a_restart() {
        let l = crate::test_support::lp::lp("auto-resume", vec![], None, plain).await;
        cut_off(&l, &[]).await;
        let went = l.agent.resume_interrupted(0).await.unwrap();
        assert_eq!(went, [l.thread]);
        l.wait("turn.ended", 2).await;
        let ends = l.bodies("turn.ended").await;
        assert_eq!(ends[0]["error_kind"], "interrupted");
        assert_eq!(ends[1]["reason"], "done");
    }

    // FR-loop-17
    #[tokio::test]
    async fn the_third_cut_in_a_row_is_left_for_the_person() {
        let l = crate::test_support::lp::lp("auto-resume-loop", vec![], None, plain).await;
        cut_off(&l, &["interrupted", "interrupted"]).await;
        assert!(l.agent.resume_interrupted(0).await.unwrap().is_empty());
        // the open turn was closed, nothing runs
        let ends = l.bodies("turn.ended").await;
        assert_eq!(ends.len(), 3);
        assert!(!l.agent.is_running(l.thread));
    }

    // FR-loop-17: the page reconnects right after a restart and opens the conversation before the resume runs
    #[tokio::test]
    async fn opening_the_conversation_before_the_resume_leaves_the_turn_for_it() {
        let l = crate::test_support::lp::lp("auto-resume-open", vec![], None, plain).await;
        cut_off(&l, &[]).await;
        l.agent.hold_cut_off_work();
        l.agent.open_thread(l.bot, None).await.unwrap();
        assert!(l.bodies("turn.ended").await.is_empty());
        let went = l.agent.resume_interrupted(0).await.unwrap();
        assert_eq!(went, [l.thread]);
        l.wait("turn.ended", 2).await;
        assert_eq!(l.bodies("turn.ended").await[1]["reason"], "done");
        // after the resume, opening closes a turn left open again (a crash) as before
        assert!(
            !l.agent
                .inner
                .holding
                .load(std::sync::atomic::Ordering::Acquire)
        );
    }

    // bug: b1a5c589
    #[test]
    fn however_often_the_page_opens_the_conversation_before_the_resume_the_turn_is_left_for_it() {
        use proptest::prelude::*;
        let n = std::sync::atomic::AtomicU32::new(0);
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        proptest!(ProptestConfig::with_cases(8), |(opens in 1usize..4, prior in 0usize..2)| {
            let k = n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            rt.block_on(async {
                let l = crate::test_support::lp::lp(&format!("auto-resume-prop{k}"), vec![], None, plain).await;
                let before: Vec<&str> = vec!["interrupted"; prior];
                cut_off(&l, &before).await;
                l.agent.hold_cut_off_work();
                for _ in 0..opens {
                    l.agent.open_thread(l.bot, None).await.unwrap();
                }
                prop_assert_eq!(l.bodies("turn.ended").await.len(), prior, "opening closed the cut-off turn");
                let went = l.agent.resume_interrupted(0).await.unwrap();
                prop_assert_eq!(went, vec![l.thread]);
                l.wait("turn.ended", prior + 2).await;
                let last = l.bodies("turn.ended").await.pop().unwrap();
                prop_assert_eq!(last["reason"].as_str(), Some("done"));
                Ok(())
            })?;
        });
    }
}
