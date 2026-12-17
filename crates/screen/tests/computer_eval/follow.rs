//! The look a person takes after an action that answers in words.

use anybot_tools::ToolOutput;

use crate::harness::Eval;

impl Eval {
    /// An action that answers in words is seen in the look a person takes next: that look decides whether step `n` worked.
    pub(crate) async fn look_after(
        &mut self,
        n: usize,
        label: &str,
        check: &dyn Fn(&ToolOutput) -> Result<(), String>,
    ) -> ToolOutput {
        let look = serde_json::json!({"action":"screenshot"});
        let after = self
            .run_step(&format!("look after {label}"), look, check, false)
            .await;
        let seen = self.rows.last().is_some_and(|r| r.ok);
        if let Some(r) = self.rows.get_mut(n - 1) {
            r.ok = seen;
            if seen {
                r.note = "seen in the next look".to_owned();
            }
        }
        after
    }
}
