//! Not sending again an operation an earlier turn started and never saw end (R-D): it may
//! already have run, so the model must check the state first instead of repeating it.

use std::collections::HashMap;

use anybot_store::Event;
use serde::Deserialize;
use serde_json::Value;

use crate::error::Result;
use crate::turn::Turn;

type Logs = (Vec<Event>, Vec<Event>, Vec<Event>, Vec<Event>);

impl Turn<'_> {
    /// The refusal text when this call repeats an unfinished operation of an earlier turn.
    /// Reads are never refused: running them again is harmless.
    pub(super) async fn unresolved_refusal(
        &self,
        kind: Option<&str>,
        name: &str,
        args: &Value,
    ) -> Result<Option<String>> {
        if kind == Some("read") {
            return Ok(None);
        }
        let (calls, started, finished, reconciled) = self.call_logs().await?;
        let hit = unresolved_among(
            &calls,
            &started,
            &finished,
            &reconciled,
            self.id,
            name,
            args,
        );
        Ok(hit.then(|| crate::words::UNRESOLVED_REFUSED.to_owned()))
    }

    /// Whether the call being written (`partial`: what is known of its arguments) may become an unfinished operation of
    /// an earlier turn: then it is not started before it is complete (INV-op-4).
    pub(in crate::turn) async fn unresolved_may_repeat(
        &self,
        kind: Option<&str>,
        name: &str,
        partial: &Value,
    ) -> Result<bool> {
        if kind == Some("read") {
            return Ok(false);
        }
        let (calls, started, finished, reconciled) = self.call_logs().await?;
        let open = open_calls(&calls, &started, &finished, &reconciled, self.id, name);
        Ok(open
            .iter()
            .any(|(args, _)| crate::looping::may_be_same(args, partial)))
    }

    async fn call_logs(&self) -> Result<Logs> {
        let db = self.agent.db();
        let thread = self.thread.id;
        let all = |kind: &'static str| db.thread_events_of_kind(thread, kind, 0, u64::MAX);
        Ok((
            all("tool.call").await?,
            all("tool.started").await?,
            all("tool.finished").await?,
            all("op.reconciled").await?,
        ))
    }
}

/// The arguments of the calls of `name` in earlier turns (not `turn`) that were started, and neither a result nor a
/// human reconciliation was recorded after it started; and whether each was written only in part (a call that was started
/// while the model was still writing it, and the turn broke off before the rest came).
fn open_calls(
    calls: &[Event],
    started: &[Event],
    finished: &[Event],
    reconciled: &[Event],
    turn: i64,
    name: &str,
) -> Vec<(Value, bool)> {
    let asked: Vec<(u64, String, Value, bool)> = calls
        .iter()
        .filter(|call| call.data.turn_id != Some(turn))
        .filter_map(|call| {
            let mut body = body_of(call);
            if body.get("name").and_then(Value::as_str) != Some(name) {
                return None;
            }
            let id = body.get("id").and_then(Value::as_str)?.to_owned();
            let partial = body.get("partial").and_then(Value::as_bool) == Some(true);
            let args = body.get_mut("args").map(Value::take).unwrap_or_default();
            Some((call.seq, id, args, partial))
        })
        .collect();
    if asked.is_empty() {
        return Vec::new();
    }
    let (begun, done, settled) = (Seqs::of(started), Seqs::of(finished), Seqs::of(reconciled));
    asked
        .into_iter()
        .filter(|(seq, id, ..)| {
            begun
                .first_after(id, *seq)
                .is_some_and(|start| !done.any_after(id, start) && !settled.any_after(id, start))
        })
        .map(|(.., args, partial)| (args, partial))
        .collect()
}

/// Where each call id (which may come back in a later turn) stands in a list of events: each list is read once,
/// however many calls are looked up in it.
struct Seqs(HashMap<String, Vec<u64>>);

impl Seqs {
    fn of(events: &[Event]) -> Self {
        let mut at: HashMap<String, Vec<u64>> = HashMap::new();
        for e in events {
            if let Some(id) = id_of(e) {
                at.entry(id).or_default().push(e.seq);
            }
        }
        at.values_mut().for_each(|seqs| seqs.sort_unstable());
        Self(at)
    }

    fn first_after(&self, id: &str, seq: u64) -> Option<u64> {
        let seqs = self.0.get(id)?;
        seqs.get(seqs.partition_point(|s| *s <= seq)).copied()
    }

    fn any_after(&self, id: &str, seq: u64) -> bool {
        self.first_after(id, seq).is_some()
    }
}

/// Whether an earlier turn (not `turn`) called `name` with `args` (or with a beginning of them: a call written in part),
/// started it, and neither a result nor a human reconciliation was recorded after it started.
pub(crate) fn unresolved_among(
    calls: &[Event],
    started: &[Event],
    finished: &[Event],
    reconciled: &[Event],
    turn: i64,
    name: &str,
    args: &Value,
) -> bool {
    open_calls(calls, started, finished, reconciled, turn, name)
        .iter()
        .any(|(was, partial)| {
            was == args || (*partial && crate::looping::starts_with_args(was, args))
        })
}

fn body_of(e: &Event) -> Value {
    serde_json::from_str(&e.data.body).unwrap_or(Value::Null)
}

/// Only the id of a body, which may be a long result.
#[derive(Deserialize)]
struct Named {
    id: Option<String>,
}

fn id_of(e: &Event) -> Option<String> {
    serde_json::from_str::<Named>(&e.data.body).ok()?.id
}

#[cfg(test)]
mod tests;
