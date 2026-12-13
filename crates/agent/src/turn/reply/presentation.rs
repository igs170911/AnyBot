//! Automatic presentation closed loop (M4 U-3/U-4/U-5): records `presentation.decided`
//! for every finished answer, validates any declarative `anybot-ui` surface block without
//! extra model calls, emits `ui.surface.created` + `presentation.rendered` on success,
//! and safely degrades with `presentation.fallback` on invalid specs.

use anybot_core::presentation::{PresentationInput, PresentationMode, decide};
use anybot_core::ui_surface::from_json;
use serde_json::{Value, json};

use crate::error::Result;
use crate::turn::Turn;

/// Extract the first fenced ```anybot-ui ... ``` block from an answer, if present.
pub(crate) fn extract_ui_block(text: &str) -> Option<&str> {
    let marker = "```anybot-ui";
    let start = text.find(marker)?;
    let rest = &text[start + marker.len()..];
    let after_line = rest.find('\n')?;
    let body = &rest[after_line + 1..];
    let end = body.find("```")?;
    Some(body[..end].trim())
}

impl Turn<'_> {
    /// Run the automatic presentation closed loop for the finished answer (INV-ui-2, INV-ui-5).
    /// Plain answers emit only `presentation.decided` with zero extra model calls.
    pub(in crate::turn) async fn presentation_shadow(&self) -> Result<()> {
        let block = extract_ui_block(&self.step_text);
        let input = PresentationInput {
            mode: PresentationMode::Rich,
            explicit_text: false,
            explicit_ui: block.is_some(),
            client_supports_ui: true,
            has_structured_data: block.is_some(),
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

        let Some(raw_block) = block else {
            return Ok(());
        };

        let parsed = serde_json::from_str::<Value>(raw_block)
            .map_err(|e| format!("invalid json: {e}"))
            .and_then(|v| from_json(&v).map_err(|e| e.to_string()));

        match parsed {
            Ok(surface) => {
                self.emit(
                    "ui.surface.created",
                    json!({
                        "surface_id": surface.surface_id,
                        "revision": surface.revision,
                        "spec": surface.to_json(),
                    }),
                )
                .await?;
                self.emit(
                    "presentation.rendered",
                    json!({
                        "surface_id": surface.surface_id,
                        "kind": "surface",
                        "reason": "auto_presentation_loop",
                    }),
                )
                .await?;
            }
            Err(reason) => {
                self.emit(
                    "presentation.fallback",
                    json!({
                        "kind": "surface",
                        "reason": reason,
                    }),
                )
                .await?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
