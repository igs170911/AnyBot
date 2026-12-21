//! Forwarding background job events (`job.started`, `job.ended`) from a hand into the host's event log.

use anybot_store::NewEvent;
use serde_json::{Value, json};

use super::{Inner, lock};

/// Parse `"<bot_id>:<thread_id>"` from a `JOB_EVENT` stream frame id.
fn parse_thread(id: &str) -> Option<(i64, i64)> {
    let (bot, thread) = id.split_once(':')?;
    Some((bot.parse().ok()?, thread.parse().ok()?))
}

/// Write a hand's `job.started` or `job.ended` event into the host's database,
/// translating `started_seq` from the hand's log sequence to the host's log sequence.
pub(crate) async fn deliver(inner: &Inner, machine_id: i64, id: &str, data: &str) {
    let Some((bot_id, thread_id)) = parse_thread(id) else {
        return;
    };
    let Ok(payload) = serde_json::from_str::<Value>(data) else {
        return;
    };
    let Some(kind) = payload.get("kind").and_then(Value::as_str) else {
        return;
    };
    let Some(mut body) = payload.get("body").cloned() else {
        return;
    };
    match kind {
        "job.started" => {
            let hand_seq = payload.get("hand_seq").and_then(Value::as_u64);
            let mut ev = NewEvent::new("job.started", "bot", body.to_string());
            ev.bot_id = Some(bot_id);
            ev.thread_id = Some(thread_id);
            if let Ok(host_seq) = inner.db.append(ev).await
                && let Some(hand_seq) = hand_seq
            {
                lock(&inner.job_seqs).insert((machine_id, hand_seq), host_seq);
            }
        }
        "job.ended" => {
            if let Some(hand_started) = body.get("started_seq").and_then(Value::as_u64)
                && let Some(host_started) =
                    lock(&inner.job_seqs).remove(&(machine_id, hand_started))
            {
                body["started_seq"] = json!(host_started);
            }
            let mut ev = NewEvent::new("job.ended", "bot", body.to_string());
            ev.bot_id = Some(bot_id);
            ev.thread_id = Some(thread_id);
            let _ = inner.db.append(ev).await;
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_thread_reads_bot_and_thread_ids() {
        assert_eq!(parse_thread("12:34"), Some((12, 34)));
        assert_eq!(parse_thread("bad"), None);
        assert_eq!(parse_thread("12:x"), None);
    }
}
