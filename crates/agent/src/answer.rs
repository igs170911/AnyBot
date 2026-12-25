//! How a thread's turn ended, for work that starts a Bot's turn and waits
//! for it (a workflow card): the same turn a message from the person starts.

use crate::agent::Agent;
use crate::error::{Error, Result};
use crate::projection::{Item, Status};

/// How often a planned try is looked for while waiting for it.
const AGAIN: std::time::Duration = std::time::Duration::from_secs(2);

/// How the last turn of a thread ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnEnd {
    /// It answered (the text may be empty), and either passed verification or needed none.
    Done(String),
    /// It answered, but required verification did not pass (INV-rule-3).
    Unverified(String),
    /// The person stopped it.
    Stopped,
    /// It failed, with the error's words.
    Failed(String),
}

impl Agent {
    /// Wait until no turn of the thread runs and say how the last one ended.
    /// A turn a restart cut off is gone on with first (FR-loop recovery).
    pub async fn turn_end(&self, thread_id: i64) -> Result<TurnEnd> {
        let mut begun = false;
        loop {
            if let Some(a) = self.active(thread_id) {
                let _ = a.ended.subscribe().wait_for(|over| *over).await;
                continue;
            }
            // the service was away: the try by itself is waited for, its failure is not the end
            if self.tries_again(thread_id).await? {
                tokio::time::sleep(AGAIN).await;
                continue;
            }
            // a restart before the turn began left only the message; tried once, in case it cannot begin
            if !std::mem::replace(&mut begun, true) && self.begin_unread(thread_id).await? {
                continue;
            }
            let found = self
                .newest_item(thread_id, |i| matches!(i, Item::Bot { .. }))
                .await?;
            let last = found.as_ref().and_then(|i| match i {
                Item::Bot {
                    text,
                    status,
                    assessment,
                    error,
                    ..
                } => Some((
                    text.clone(),
                    *status,
                    assessment
                        .as_deref()
                        .and_then(anybot_core::TaskAssessment::parse),
                    error.as_ref().map(|e| e.message.clone()),
                )),
                _ => None,
            });
            match last {
                Some((
                    text,
                    Status::Done,
                    Some(
                        anybot_core::TaskAssessment::Unverified
                        | anybot_core::TaskAssessment::Partial
                        | anybot_core::TaskAssessment::Blocked,
                    ),
                    _,
                )) => return Ok(TurnEnd::Unverified(text)),
                Some((text, Status::Done, _, _)) => return Ok(TurnEnd::Done(text)),
                Some((_, Status::Stopped, _, _)) => return Ok(TurnEnd::Stopped),
                Some((_, Status::Failed, _, e)) => {
                    return Ok(TurnEnd::Failed(e.unwrap_or_default()));
                }
                Some((_, Status::Interrupted | Status::Running, _, _)) => {
                    match self.resume(thread_id).await {
                        Ok(()) | Err(Error::Busy) => {}
                        Err(e) => return Err(e),
                    }
                }
                None => return Ok(TurnEnd::Failed(String::new())),
            }
        }
    }
}

#[cfg(test)]
mod tests;
