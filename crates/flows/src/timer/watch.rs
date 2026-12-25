//! A look at a watched page: read it (no model is asked), compare with the
//! last look, and start a run only when what counts has changed.

use anybot_store::FlowWatch;
use serde_json::json;

use super::due::{LOOK_BACK, coded};
use super::{KIND, Timer, schedule_event};
use crate::engine::By;
use crate::error::Error;
use crate::graph::Graph;
use crate::hands::Fail;
use crate::watching::{changed, sees};
use crate::words;

/// A page that could not be read this many times in a row ...
const FAILS: i64 = 3;
/// ... over at least this long pauses the workflow: a short time without a
/// network does not.
const FAILING_MS: i64 = 6 * 3_600_000;

impl Timer {
    /// Whether workflow `flow` watches a page it has not looked at yet. One
    /// paused because the page before could not be read goes on.
    pub(super) async fn new_page(&self, flow: i64, g: &Graph) -> Result<bool, Error> {
        let Some((w, _)) = g.watch() else {
            return Ok(false);
        };
        let row = self.db().flow_watch(flow).await?;
        if row.is_some_and(|r| r.url == w.url && r.words == w.words) {
            return Ok(false);
        }
        let job = self.db().job(KIND, flow).await?;
        if job.is_some_and(|j| j.paused_ms.is_some() && !j.paused_why.is_empty()) {
            let now = Some(self.clock.now_ms());
            self.db()
                .resume_job(KIND, flow, now, schedule_event(flow, false, ""))
                .await?;
        }
        Ok(true)
    }

    /// What the last run for a change was told, when it failed: the change
    /// still has to be told. One a restart cut off goes on.
    async fn missed(&self, flow: i64) -> Result<Option<String>, Error> {
        let runs = self.db().flow_runs(flow, None, LOOK_BACK).await?;
        let Some(last) = runs.into_iter().find(|r| r.by == "watch") else {
            return Ok(None);
        };
        if last.state != "interrupted" {
            return Ok((last.state == "failed").then_some(last.input));
        }
        match self.flows.resume(last.id).await {
            // another run is going: the next look tries again
            Ok(()) | Err(Error::AlreadyRunning | Error::Wrong(_)) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Look at the page workflow `flow` watches. What was seen moves on only
    /// when the run for a change was taken, and a change whose run did not
    /// get to its end is told again, so no change is lost.
    pub(super) async fn look(&self, flow: i64) -> Result<(), Error> {
        let (_, g) = self.flows.graph(flow).await?;
        let Some((w, _)) = g.watch() else {
            return Ok(());
        };
        let Some(url) = w.address() else {
            return Ok(());
        };
        let read = self.flows.hands().read_page(url.clone()).await;
        // changed, paused or deleted while the page was read: this look does not count
        let Ok((_, after)) = self.flows.graph(flow).await else {
            return Ok(());
        };
        let job = self.db().job(KIND, flow).await?;
        if after.watch() != g.watch() || job.is_none_or(|j| j.paused_ms.is_some()) {
            return Ok(());
        }
        let now = self.clock.now_ms();
        let last = self.db().flow_watch(flow).await?;
        let mut row = last
            .filter(|r| r.url == w.url && r.words == w.words)
            .unwrap_or_else(|| FlowWatch {
                flow_id: flow,
                url: w.url.clone(),
                words: w.words.clone(),
                ..FlowWatch::default()
            });
        row.checked_ms = now;
        let page = match read {
            Ok(p) => p,
            Err(Fail(why)) => return self.unread(row, why, now).await,
        };
        (row.fails, row.failing_ms, row.why) = (0, None, String::new());
        let seen = sees(&page, &w.words);
        let diff = row.seen.as_ref().and_then(|b| changed(b, &seen));
        // a run for the page watched before this one is none of this page's
        let ran = row.changed_ms.is_some();
        if (ran || diff.is_some()) && !self.bots_there(flow, &g).await? {
            return Ok(());
        }
        let missed = if ran { self.missed(flow).await? } else { None };
        let news = diff.map(|(gone, new)| words::page_changed(&url, &gone, &new));
        let changed_ms = news.as_ref().map(|_| now).or(row.changed_ms);
        let told: Vec<String> = missed.into_iter().chain(news).collect();
        if !told.is_empty() {
            match self.flows.run(flow, By::Watch, &told.join("\n\n")).await {
                Ok(_) | Err(Error::NoSteps) => row.changed_ms = changed_ms,
                // the line is full: the next look finds the change again
                Err(Error::QueueFull) => {
                    self.db().set_flow_watch(row).await?;
                    return Ok(());
                }
                Err(e) => return Err(e),
            }
        }
        row.seen = Some(seen);
        self.db().set_flow_watch(row).await?;
        Ok(())
    }

    /// The page could not be read: remember why, and pause when it goes on.
    async fn unread(&self, mut row: FlowWatch, why: String, now: i64) -> Result<(), Error> {
        row.fails += 1;
        let since = *row.failing_ms.get_or_insert(now);
        row.why.clone_from(&why);
        let (flow, fails) = (row.flow_id, row.fails);
        self.db().set_flow_watch(row).await?;
        if fails >= FAILS && now - since >= FAILING_MS {
            let why = coded("flow_watch_failed", &json!({ "why": why }));
            let event = schedule_event(flow, true, &why);
            self.db().pause_job(KIND, flow, &why, event).await?;
        }
        Ok(())
    }
}
