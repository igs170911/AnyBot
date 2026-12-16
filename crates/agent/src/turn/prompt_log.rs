//! What a step's prompt looks like in the activity log: not the whole prompt but what was added
//! to the one before it. Inside a turn that is the step before (what is the same at the start of
//! it, when the history was changed); a turn's first step builds on
//! the last prompt this conversation logged (kept in memory), as far as the two start the same.
//! `Agent::step_prompt` puts it back together; with nothing the same at the start, or after a
//! restart, the whole prompt is written.

use serde_json::{Value, json};

use super::Turn;
use crate::error::Result;
use crate::looping::prompt_json;

/// A prompt older than this is not built on: the upkeep removes old prompts.
const FRESH_MS: i64 = 24 * 3600 * 1000;
/// Conversations whose last prompt is kept.
const KEPT: usize = 16;

/// The last prompt a conversation logged, as written (big messages are blob references).
pub(crate) struct Logged {
    turn: i64,
    step: u32,
    at_ms: i64,
    messages: Vec<Value>,
}

impl Turn<'_> {
    /// Write the `step.prompt` event of this step; `body` holds everything but the messages.
    pub(super) async fn log_prompt(&mut self, mut body: Value) -> Result<()> {
        let grew = !self.prompt_dirty && self.step > 1;
        let shown = if grew {
            self.messages.get(self.sent.len()..).unwrap_or_default()
        } else {
            &self.messages
        };
        let mut list = prompt_json(shown);
        crate::prompt_blobs::offload(self.agent.db(), &mut list).await;
        let mut added = list.as_array().cloned().unwrap_or_default();
        let after = if grew {
            Some((self.id, self.step - 1, self.sent.len()))
        } else {
            let base = if self.step > 1 {
                // changed inside the turn (a summary, a collapse): as much of the step before as is the same
                let same = same_start(&self.sent, &added);
                (same > 0).then_some((self.id, self.step - 1, same))
            } else {
                self.agent.last_prompt(self.thread.id, &added)
            };
            if let Some((_, _, same)) = base {
                added.drain(..same);
            }
            base
        };
        if let Some((turn, step, len)) = after {
            body["after"] = json!({ "step": step, "len": len });
            if turn != self.id {
                body["after"]["turn"] = json!(turn);
            }
        }
        body["messages"] = Value::Array(added.clone());
        if grew {
            self.sent.extend(added);
        } else if let Some((_, _, same)) = after {
            self.sent.truncate(same);
            self.sent.extend(added);
        } else {
            self.sent = added;
        }
        self.prompt_dirty = false;
        self.emit_step("step.prompt", body).await?;
        self.agent
            .keep_prompt(self.thread.id, self.id, self.step, self.sent.clone());
        Ok(())
    }
}

/// How many messages two prompts start with in common.
fn same_start(a: &[Value], b: &[Value]) -> usize {
    a.iter().zip(b).take_while(|(x, y)| x == y).count()
}

impl crate::Agent {
    /// The prompt of this conversation's last step, if `full` starts with some of it: the turn and
    /// step it was logged at, and how many messages are the same.
    fn last_prompt(&self, thread: i64, full: &[Value]) -> Option<(i64, u32, usize)> {
        let kept = crate::agent::lock(&self.inner.prompts);
        let last = kept.get(&thread)?;
        let fresh = crate::agent::now_ms() - last.at_ms < FRESH_MS;
        let same = last
            .messages
            .iter()
            .zip(full)
            .take_while(|(a, b)| a == b)
            .count();
        (fresh && same > 0).then_some((last.turn, last.step, same))
    }

    fn keep_prompt(&self, thread: i64, turn: i64, step: u32, messages: Vec<Value>) {
        let mut kept = crate::agent::lock(&self.inner.prompts);
        if kept.len() >= KEPT && !kept.contains_key(&thread) {
            kept.clear();
        }
        let at_ms = crate::agent::now_ms();
        kept.insert(
            thread,
            Logged {
                turn,
                step,
                at_ms,
                messages,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::gateway::Gateway;
    use crate::test_support::{Fake, temp_db};

    fn agent(name: &str) -> crate::Agent {
        let gw: Arc<dyn Gateway> = Arc::new(Fake::default());
        crate::Agent::new(temp_db(name), gw)
    }

    fn list(ids: &[&str]) -> Vec<Value> {
        ids.iter()
            .map(|t| json!({ "role": "user", "text": t }))
            .collect()
    }

    #[tokio::test]
    async fn a_new_prompt_builds_on_what_it_starts_with_in_common() {
        let a = agent("prompt-log-same");
        assert_eq!(a.last_prompt(5, &list(&["a"])), None, "nothing kept yet");
        a.keep_prompt(5, 3, 2, list(&["a", "b", "c"]));
        assert_eq!(a.last_prompt(5, &list(&["a", "b", "x"])), Some((3, 2, 2)));
        assert_eq!(
            a.last_prompt(5, &list(&["a", "b", "c", "d"])),
            Some((3, 2, 3))
        );
        assert_eq!(
            a.last_prompt(5, &list(&["x", "b"])),
            None,
            "nothing in common"
        );
        assert_eq!(
            a.last_prompt(6, &list(&["a"])),
            None,
            "another conversation"
        );
    }

    #[tokio::test]
    async fn an_old_prompt_is_not_built_on_and_the_memory_is_bounded() {
        let a = agent("prompt-log-old");
        a.keep_prompt(1, 1, 1, list(&["a"]));
        crate::agent::lock(&a.inner.prompts)
            .get_mut(&1)
            .unwrap()
            .at_ms -= 2 * FRESH_MS;
        assert_eq!(
            a.last_prompt(1, &list(&["a"])),
            None,
            "the upkeep may have removed it"
        );
        for t in 0..40 {
            a.keep_prompt(t, 1, 1, list(&["a"]));
        }
        assert!(crate::agent::lock(&a.inner.prompts).len() <= KEPT);
        assert_eq!(same_start(&list(&["a", "b"]), &list(&["a", "c"])), 1);
    }
}
