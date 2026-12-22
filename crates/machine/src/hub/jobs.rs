//! A hand's background command events (`job.started`, `job.ended`) in the host's log.
//!
//! The hand sends an event until it hears that the host has it, so one can come twice; which machine it is from and
//! its seq there are kept in the body, so it is written once and an end finds its start whoever restarted meanwhile
//! (INV-job-2).

use anybot_store::{Event, NewEvent};
use serde_json::{Value, json};

use super::Inner;

/// Parse `"<bot_id>:<thread_id>"` from a `JOB_EVENT` stream frame id.
fn parse_thread(id: &str) -> Option<(i64, i64)> {
    let (bot, thread) = id.split_once(':')?;
    Some((bot.parse().ok()?, thread.parse().ok()?))
}

/// Write a hand's event into the host's log unless it is there. The seq in the hand's log that the host is done with;
/// `None` when it could not be written, so the hand sends it again at its next connection.
pub(crate) async fn deliver(inner: &Inner, machine: i64, id: &str, data: &str) -> Option<u64> {
    let payload: Value = serde_json::from_str(data).ok()?;
    let hand_seq = payload["hand_seq"].as_u64()?;
    let kind = payload["kind"].as_str().unwrap_or_default();
    let (Some((bot, thread)), Some(mut body)) =
        (parse_thread(id), payload["body"].as_object().cloned())
    else {
        return Some(hand_seq);
    };
    if !matches!(kind, "job.started" | "job.ended") {
        return Some(hand_seq);
    }
    let _one = inner.job_log.lock().await;
    let of = |e: &Event, key: &str| {
        serde_json::from_str::<Value>(&e.data.body)
            .ok()
            .and_then(|b| b.get(key)?.as_u64())
    };
    let from_here = |e: &Event, seq: u64| {
        of(e, "machine") == u64::try_from(machine).ok() && of(e, "hand_seq") == Some(seq)
    };
    let had = |kind: &'static str| inner.db.thread_events_of_kind(thread, kind, 0, u64::MAX);
    let ends = had("job.ended").await.ok()?;
    let starts = had("job.started").await.ok()?;
    let same = if kind == "job.started" {
        &starts
    } else {
        &ends
    };
    if same.iter().any(|e| from_here(e, hand_seq)) {
        return Some(hand_seq);
    }
    if kind == "job.ended" {
        let start = body
            .get("started_seq")
            .and_then(Value::as_u64)
            .and_then(|s| starts.iter().find(|e| from_here(e, s)))
            .map(|e| e.seq);
        let known_end = start.is_some() && ends.iter().any(|e| of(e, "started_seq") == start);
        // a command the host never heard of, lost before it could tell anything
        let nothing_to_tell = start.is_none() && body.get("by") == Some(&json!("restart"));
        if known_end || nothing_to_tell {
            return Some(hand_seq);
        }
        body.insert("started_seq".to_owned(), json!(start));
    }
    body.insert("machine".to_owned(), json!(machine));
    body.insert("hand_seq".to_owned(), json!(hand_seq));
    let mut ev = NewEvent::new(kind, "bot", Value::Object(body).to_string());
    ev.bot_id = Some(bot);
    ev.thread_id = Some(thread);
    match inner.db.append(ev).await {
        Ok(_) => Some(hand_seq),
        Err(e) => {
            eprintln!("could not write a background command of machine {machine}: {e}");
            None
        }
    }
}

#[cfg(test)]
mod tests;
