//! Telling the thread about a command moved to the background (#292): a
//! `job.started` event now and a `job.ended` event when it ends, which the
//! loop turns into a notice for the model.

use std::sync::Arc;

use anybot_store::{Db, NewEvent, Vault};
use anybot_tools::ToolContext;
use serde_json::{Value, json};

use super::jobs::{Job, Screen};

/// Most trailing characters of a background command's output kept on `job.ended`.
const TAIL_CHARS: usize = 2000;

fn event(bot_id: i64, thread_id: i64, kind: &str, body: &Value) -> NewEvent {
    let mut e = NewEvent::new(kind, "bot", body.to_string());
    e.bot_id = Some(bot_id);
    e.thread_id = Some(thread_id);
    e
}

fn tail_chars(text: &str, n: usize) -> String {
    let total = text.chars().count();
    text.chars().skip(total.saturating_sub(n)).collect()
}

async fn mask(vault: Option<&Vault>, db: &Db, text: &str) -> String {
    let Some(v) = vault else {
        return text.to_owned();
    };
    match v.redactor(db).await {
        Ok(r) => r.redact(text),
        Err(_) => text.to_owned(),
    }
}

/// Write `job.started` before returning, then spawn a watcher to write `job.ended` once the command ends.
/// Takes only `vault` (not `Files`) so the detached watcher never keeps `Jobs` alive past drop.
pub(crate) async fn background(vault: Option<Vault>, job: &Arc<Job>, ctx: &ToolContext) {
    let (db, bot, thread, job) = (ctx.db.clone(), ctx.bot_id, ctx.thread_id, job.clone());
    let interactive = matches!(job.screen, Screen::Pty(_));
    let started = json!({
        "id": job.id,
        "command": job.command,
        "interactive": interactive,
    });
    let seq = db
        .append(event(bot, thread, "job.started", &started))
        .await
        .ok();
    tokio::spawn(async move { watch_end(vault, db, bot, thread, job, seq).await });
}

async fn watch_end(
    vault: Option<Vault>,
    db: Db,
    bot: i64,
    thread: i64,
    job: Arc<Job>,
    seq: Option<u64>,
) {
    let mut exit = job.exit.clone();
    let code = match exit.wait_for(Option::is_some).await {
        Ok(c) => c.unwrap_or(-1),
        Err(_) => -1,
    };
    let raw_tail = tail_chars(&job.text(), TAIL_CHARS);
    let masked_tail = mask(vault.as_ref(), &db, &raw_tail).await;
    let trimmed = masked_tail.trim();
    let mut body = json!({
        "id": job.id,
        "command": job.command,
        "exit": code,
        "secs": job.began.elapsed().as_secs(),
        "by": job.stopped_by(),
        "started_seq": seq,
    });
    if !trimmed.is_empty() {
        body["tail"] = json!(trimmed);
    }
    let _ = db.append(event(bot, thread, "job.ended", &body)).await;
}

#[cfg(test)]
mod tests {
    use super::tail_chars;

    #[test]
    fn tail_chars_keeps_the_last_n_unicode_characters() {
        assert_eq!(tail_chars("abc", 10), "abc");
        assert_eq!(tail_chars("abcdef", 3), "def");
        assert_eq!(tail_chars("音檔產生完成！", 3), "完成！");
        assert_eq!(tail_chars("", 5), "");
    }
}
