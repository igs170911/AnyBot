//! What the gate writes down about a decision (FR-gate-22) and what it tells
//! the model when it blocks.

use anybot_store::GateRule;
use serde_json::{Value, json};

use super::PermissionGate;
use super::judge::{Judgement, Why};
use anybot_tools::GateCall;

impl PermissionGate {
    /// The decision as one entry of the activity log (FR-gate-22).
    pub(crate) async fn log(
        &self,
        call: &GateCall,
        j: &Judgement,
        rules: &[GateRule],
        result: &str,
        by: &str,
    ) {
        let results: Vec<Value> = j
            .results
            .iter()
            .map(|(a, v)| {
                let note = v
                    .rule
                    .and_then(|id| rules.iter().find(|r| r.id == id))
                    .map(|r| r.note.clone());
                json!({
                    "category": a.category, "action": a.action, "target": a.target,
                    "outcome": v.outcome.name(), "rule": v.rule, "note": note,
                })
            })
            .collect();
        let body = json!({
            "id": call.call_id, "tool": call.tool, "mode": j.mode.name(), "why": j.why.code(),
            "machine": j.machine, "results": results, "result": result, "by": by,
            "risk": j.risk().as_str(),
        });
        self.emit(call, "gate.decided", body).await;
    }

    /// The reason a blocked call gives the model.
    pub(crate) fn blocked_reason(j: &Judgement, rules: &[GateRule]) -> String {
        if j.why == Why::OwnData {
            return "blocked: this is a protected place (AnyBot's own data folder, or a write to a shell startup file, ~/.ssh, .git/hooks or .git/config) that no rule and no mode opens. It cannot be done; do not retry it, and do not try another way to change it".to_owned();
        }
        let rule = j.rule.and_then(|id| rules.iter().find(|r| r.id == id));
        match rule {
            Some(r) => format!(
                "blocked by a permission rule ({} {} {}). It cannot be done; do not retry it, find another way",
                r.category, r.action, r.target
            ),
            None => "blocked by a permission rule".to_owned(),
        }
    }
}
