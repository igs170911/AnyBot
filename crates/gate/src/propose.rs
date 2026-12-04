//! `propose_rule`: a Bot offers a rule of "always" or "never" (09-2 FR-rule-8). It only makes a
//! candidate in the rules table, which the user must say yes to in the chat; the Bot cannot see
//! or change a rule that exists.

use anybot_store::{Error, Hook, NewGateRule, Proposed};
use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput};
use serde_json::{Value, json};

use crate::words;

#[cfg(test)]
mod tests;

/// The tool `propose_rule(when, value, do, replace?, moment?, why?, example?, note?)`.
#[derive(Debug, Default, Clone, Copy)]
pub struct ProposeRule;

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// The rule a call asks for, as a candidate.
fn rule_of(args: &Value) -> Option<NewGateRule> {
    Some(NewGateRule {
        category: "text".into(),
        action: text(args, "when")?,
        target: text(args, "value")?,
        machine: "*".into(),
        result: "allow".into(),
        note: text(args, "note").unwrap_or_default(),
        enabled: true,
        hook: Hook {
            phase: text(args, "moment").unwrap_or_else(|| "reply".into()),
            how: text(args, "do")?,
            replace: text(args, "replace").unwrap_or_default(),
            status: "candidate".into(),
            ..Hook::default()
        },
    })
}

impl Tool for ProposeRule {
    fn name(&self) -> &str {
        "propose_rule"
    }

    fn description(&self) -> &str {
        words::PROPOSE_DESC
    }

    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "when": { "type": "string", "description": words::PROPOSE_WHEN },
                "value": { "type": "string", "description": words::PROPOSE_VALUE },
                "do": { "type": "string", "description": words::PROPOSE_DO },
                "replace": { "type": "string", "description": words::PROPOSE_REPLACE },
                "moment": { "type": "string", "description": words::PROPOSE_MOMENT },
                "why": { "type": "string", "description": words::PROPOSE_WHY },
                "example": { "type": "string", "description": words::PROPOSE_EXAMPLE },
                "note": { "type": "string", "description": words::PROPOSE_NOTE },
            },
            "required": ["when", "value", "do"],
        })
    }

    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            let Some(rule) = rule_of(&args) else {
                return ToolOutput::error(words::PROPOSE_NEEDS);
            };
            let why = text(&args, "why").unwrap_or_default();
            let got = ctx
                .db
                .gate_propose(ctx.bot_id, rule, text(&args, "example"))
                .await;
            let (r, said) = match got {
                Ok(Proposed::New(r)) => (r, words::proposed(false)),
                Ok(Proposed::Added(r)) => (r, words::proposed(true)),
                Ok(Proposed::Active(_)) => return ToolOutput::ok(words::ALREADY),
                Ok(Proposed::Dismissed(_)) => return ToolOutput::ok(words::TURNED_DOWN),
                Err(Error::BadRule(code)) => return ToolOutput::error(words::refused(&code)),
                Err(e) => return ToolOutput::error(e.to_string()),
            };
            let detail = json!({ "kind": "rule_propose", "rule_id": r.id, "why": why });
            ToolOutput::ok(said).with_detail(detail)
        })
    }
}
