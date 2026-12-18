//! Not sending again an operation an earlier turn started and never saw end (R-D): it may
//! already have run, so the model must check the state first instead of repeating it.

use anybot_store::Event;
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
    calls
        .iter()
        .filter_map(|call| {
            let body = body_of(call);
            if call.data.turn_id == Some(turn)
                || body.get("name").and_then(Value::as_str) != Some(name)
            {
                return None;
            }
            let id = id_of(call)?;
            let start = started
                .iter()
                .filter(|e| e.seq > call.seq && id_of(e).as_deref() == Some(id.as_str()))
                .map(|e| e.seq)
                .min()?;
            let ended = |list: &[Event]| {
                list.iter()
                    .any(|e| e.seq > start && id_of(e).as_deref() == Some(id.as_str()))
            };
            if ended(finished) || ended(reconciled) {
                return None;
            }
            let partial = body.get("partial").and_then(Value::as_bool) == Some(true);
            Some((body.get("args").cloned().unwrap_or(Value::Null), partial))
        })
        .collect()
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

fn id_of(e: &Event) -> Option<String> {
    body_of(e)
        .get("id")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

#[cfg(test)]
mod tests;
