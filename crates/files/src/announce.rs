//! Telling the thread about a command moved to the background (#292): a
//! `job.started` event now and a `job.ended` event when it ends, which the
//! loop turns into a notice for the model.

use std::sync::Arc;

use anybot_store::{Db, NewEvent};
use anybot_tools::ToolContext;
use serde_json::{Value, json};

use super::jobs::Job;

fn event(bot_id: i64, thread_id: i64, kind: &str, body: &Value) -> NewEvent {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    e.bot_id = Some(bot_id);
    e.thread_id = Some(thread_id);
    e
}

/// Write `job.started` now and `job.ended` once the command ends.
pub(crate) fn background(job: &Arc<Job>, ctx: &ToolContext) {
    let (db, bot, thread, job) = (ctx.db.clone(), ctx.bot_id, ctx.thread_id, job.clone());
    tokio::spawn(async move { watch(db, bot, thread, job).await });
}

async fn watch(db: Db, bot: i64, thread: i64, job: Arc<Job>) {
    let started = json!({ "id": job.id, "command": job.command });
    let seq = db
        .append(event(bot, thread, "job.started", &started))
        .await
        .ok();
    let mut exit = job.exit.clone();
    let code = match exit.wait_for(Option::is_some).await {
        Ok(c) => c.unwrap_or(-1),
        Err(_) => -1,
    };
    let body = json!({
        "id": job.id,
        "command": job.command,
        "exit": code,
        "secs": job.began.elapsed().as_secs(),
        "by": job.stopped_by(),
        "started_seq": seq,
    });
    let _ = db.append(event(bot, thread, "job.ended", &body)).await;
}
