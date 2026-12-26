//! How many tokens a conversation is: guessed from the characters, corrected by
//! what the service says it really read (NFR-loop-5).

use anybot_provider::Message;
use anybot_store::{BotModel, Event};
use serde_json::Value;

use super::context::{part_tokens, text_tokens};

/// How far the service's count may be from the guess and still be believed.
const FACTORS: (f64, f64) = (0.3, 3.0);

/// Measures the conversation. The turn and the length bar both take what they know
/// from the activity log ([`Estimator::recall`]), so they come to the same length.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Estimator {
    factor: f64,
    /// The longest prompt the model is known to have read.
    most: u64,
    /// How long an external agent said its own conversation is in the current call: tokens, and what it reads at most.
    pub said: Option<(u64, u64)>,
}

impl Default for Estimator {
    fn default() -> Self {
        Self {
            factor: 1.0,
            most: 0,
            said: None,
        }
    }
}

impl Estimator {
    /// The guess before correction.
    pub(crate) fn raw(messages: &[Message], tools: &[anybot_provider::Tool]) -> u64 {
        let msgs: f64 = messages
            .iter()
            .map(|m| 4.0 + m.content.iter().map(part_tokens).sum::<f64>())
            .sum();
        let defs: f64 = tools
            .iter()
            .map(|t| {
                text_tokens(&t.name)
                    + text_tokens(&t.description)
                    + text_tokens(&t.parameters.to_string())
            })
            .sum();
        (msgs + defs).round() as u64
    }

    /// The corrected guess.
    pub(crate) fn estimate(&self, messages: &[Message], tools: &[anybot_provider::Tool]) -> u64 {
        (Self::raw(messages, tools) as f64 * self.factor).round() as u64
    }

    /// Learn from one call: it was guessed at `raw` and the service counted `actual`.
    /// A count far below the guess left something out (the cached part, say) and teaches nothing.
    pub(crate) fn learn(&mut self, raw: u64, actual: u64) {
        self.most = self.most.max(actual);
        if raw == 0 {
            return;
        }
        let ratio = actual as f64 / raw as f64;
        if ratio >= FACTORS.0 {
            self.factor = ratio.min(FACTORS.1);
        }
    }

    /// Whether the model has read a prompt about this long before: a conversation that
    /// grew by a message or two since is not another matter.
    pub(crate) fn was_read(&self, tokens: u64) -> bool {
        tokens <= self.most + self.most / 4
    }

    /// Learn from the calls in the log, oldest first: those of `model`, or how any
    /// model counted when it has none yet.
    pub(crate) fn recall(&mut self, events: &[Event], model: Option<&BotModel>) {
        let calls: Vec<Call> = events.iter().filter_map(Call::of).collect();
        let own =
            |c: &Call| model.is_some_and(|m| c.by.0 == Some(m.provider_id) && c.by.1 == m.model);
        if calls.iter().any(own) {
            for c in calls.iter().filter(|c| own(c)) {
                self.learn(c.raw, c.actual);
            }
            return;
        }
        let most = self.most;
        for c in &calls {
            self.learn(c.raw, c.actual);
        }
        self.most = most;
    }
}

/// One `model.call` of the log that says how much was read.
struct Call {
    by: (Option<i64>, String),
    raw: u64,
    /// The whole prompt: most of a long conversation is read from the prompt cache.
    actual: u64,
}

impl Call {
    fn of(e: &Event) -> Option<Self> {
        if e.data.kind != "model.call" {
            return None;
        }
        let b: Value = serde_json::from_str(&e.data.body).ok()?;
        let num = |k: &str| b.get(k).and_then(Value::as_u64).unwrap_or(0);
        let actual = num("input") + num("cache_read") + num("cache_write");
        let raw = num("est_input");
        (actual > 0 && raw > 0).then(|| Self {
            by: (
                b.get("provider_id").and_then(Value::as_i64),
                b.get("model").and_then(Value::as_str).unwrap_or("").into(),
            ),
            raw,
            actual,
        })
    }
}

#[cfg(test)]
mod tests;
