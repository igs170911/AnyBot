//! A rule found in a conversation (09-2 FR-rule-15 to 17): what the person wants always or never
//! is not written into memory but into the rules table as a candidate. The same rule seen again
//! is the same candidate with one more example; at the third the user is asked, or at once when
//! he said it outright.

use anybot_store::{Hook, NewGateRule, Proposed};
use serde_json::Value;

use super::Curation;
use super::apply::Item;

/// How many examples a candidate needs before the user is asked (FR-rule-17).
pub const ASK_AT: usize = 3;

/// A rule the model found, as it wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleOp {
    /// The condition block.
    pub when: String,
    /// The block's value.
    pub value: String,
    /// What to do: `fix`, `retry`, `ask` or `flag`.
    pub how: String,
    /// What a fix puts in.
    pub replace: String,
    /// The moment: `reply`, `message` or `after`.
    pub moment: String,
    /// Why this rule, one sentence for the card.
    pub why: String,
    /// The text that was wrong, the first test case.
    pub example: Option<String>,
    /// The person said it outright ("always …", "never again …").
    pub explicit: bool,
}

fn text(v: &Value, key: &str) -> Option<String> {
    let s = v.get(key)?.as_str()?.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

impl RuleOp {
    /// The rule in one item of the model's answer.
    pub fn parse(v: &Value) -> Option<Self> {
        Some(Self {
            when: text(v, "when")?,
            value: text(v, "value")?,
            how: text(v, "do")?,
            replace: text(v, "replace").unwrap_or_default(),
            moment: text(v, "moment").unwrap_or_else(|| "reply".into()),
            why: text(v, "why").unwrap_or_default(),
            example: text(v, "example"),
            explicit: v.get("explicit").and_then(Value::as_bool) == Some(true),
        })
    }
}

impl Curation {
    /// Make or add to the candidate. The item for the chat is made only when the user is to be
    /// asked now.
    pub(super) async fn rule(&self, bot: i64, op: &RuleOp) -> Option<Item> {
        let new = NewGateRule {
            category: "text".into(),
            action: op.when.clone(),
            target: op.value.clone(),
            machine: "*".into(),
            result: "allow".into(),
            note: String::new(),
            enabled: true,
            hook: Hook {
                phase: op.moment.clone(),
                how: op.how.clone(),
                replace: op.replace.clone(),
                ..Hook::default()
            },
        };
        let got = self
            .inner
            .db
            .gate_propose(bot, new, op.example.clone())
            .await
            .ok()?;
        let (Proposed::New(r) | Proposed::Added(r)) = got else {
            return None;
        };
        // the third example is the one that asks; a rule said outright asks at once
        let third = r.hook.cases.len() == ASK_AT && r.hook.cases.last() == op.example.as_ref();
        if !(op.explicit || third) {
            return None;
        }
        Some(Item {
            note_id: r.id,
            title: String::new(),
            action: "rule",
            version: None,
            before: None,
            text: op.why.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    // FR-rule-15
    #[test]
    fn a_rule_in_the_answer_needs_a_block_a_value_and_a_way() {
        let ok =
            RuleOp::parse(&json!({ "when": "emoji", "value": "*", "do": "fix", "explicit": true }));
        let ok = ok.unwrap();
        assert_eq!(
            (ok.moment.as_str(), ok.explicit, ok.example),
            ("reply", true, None)
        );
        assert!(RuleOp::parse(&json!({ "when": "emoji", "do": "fix" })).is_none());
        assert!(RuleOp::parse(&json!({ "when": " ", "value": "*", "do": "fix" })).is_none());
    }
}
