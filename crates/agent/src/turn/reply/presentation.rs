//! The presentation an answer could take (M4 U-3), recorded as a shadow decision: nothing is shown
//! differently and no model is asked.

use anybot_core::presentation::{PresentationInput, PresentationMode, decide};
use serde_json::json;

use crate::error::Result;
use crate::turn::Turn;

impl Turn<'_> {
    /// Record what the policy would suggest for this answer (INV-ui-2). Structured data from verified
    /// tool results is not wired in yet, so none is assumed.
    pub(in crate::turn) async fn presentation_shadow(&self) -> Result<()> {
        let input = PresentationInput {
            mode: PresentationMode::Rich,
            explicit_text: false,
            explicit_ui: false,
            client_supports_ui: true,
            has_structured_data: false,
            row_count: 0,
            is_time_series: false,
            has_formula: false,
            is_comparison: false,
            is_workflow: false,
        };
        let d = decide(input);
        self.emit(
            "presentation.decided",
            json!({
                "eligible": d.eligible,
                "kind": d.kind.as_str(),
                "reason": d.reason_code,
                "mode": input.mode.as_str(),
            }),
        )
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
