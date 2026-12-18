//! What the gate writes down about a decision (FR-gate-22) and what it tells
//! the model when it blocks.

use std::path::Path;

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
    pub(crate) fn blocked_reason(j: &Judgement, rules: &[GateRule], work: &Path) -> String {
        if j.why == Why::OwnData {
            return format!(
                "blocked by AnyBot's built-in protection (AnyBot's own data folder, or a write to a shell startup file, ~/.ssh, .git/hooks, .git/config, or an agent's settings that run commands by themselves such as .claude/settings.json and .mcp.json). The user did not refuse this and it is not their choice: do not tell them they refused. No rule or mode opens that place, so do not retry that path. To save a file, write it in this Bot's work folder: {}",
                work.display()
            );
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::judge::Why;
    use crate::matcher::Outcome;
    use anybot_core::Mode;

    #[test]
    fn the_own_data_block_says_it_is_not_the_users_refusal_and_names_the_work_folder() {
        let mut j = Judgement::broken(Mode::Rules);
        (j.outcome, j.why) = (Outcome::Block, Why::OwnData);
        let said = PermissionGate::blocked_reason(&j, &[], Path::new("/w/bot-1"));
        assert!(said.contains("did not refuse"), "{said}");
        assert!(said.contains("/w/bot-1"), "{said}");
        assert!(!said.contains("do not try another way"), "{said}");
    }
}
