//! The work notes (FR-thr-1, FR-loop-11): the Bot's own plan and progress for
//! one conversation. Each call writes the whole notes as a `work.notes` event;
//! the latest one is put back word for word after a summary, so the notes are
//! never summarised away. The user sees them in the steps list.

use serde_json::{Value, json};

use crate::{BoxFuture, Tool, ToolContext, ToolOutput};

/// The event that holds the notes.
pub const NOTES_EVENT: &str = "work.notes";

/// Longest notes, in characters: a plan, not a diary.
const MAX_CHARS: usize = 4000;

pub(crate) struct WorkNotes;

impl Tool for WorkNotes {
    fn name(&self) -> &str {
        "work_notes"
    }
    fn description(&self) -> &str {
        crate::words::NOTES_DESC
    }
    fn notes(&self) -> &[crate::Note] {
        crate::words::NOTES_NOTES
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": { "notes": { "type": "string", "description": crate::words::NOTES_ARG } },
            "required": ["notes"],
        })
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        let args = crate::args::coerce(&self.schema(), args);
        Box::pin(async move {
            let args = match args {
                Ok(a) => a,
                Err(e) => return ToolOutput::error(e),
            };
            let text = args["notes"].as_str().unwrap_or_default().trim().to_owned();
            let n = text.chars().count();
            if n > MAX_CHARS {
                return ToolOutput::error(crate::words::notes_too_long(n, MAX_CHARS));
            }
            match ctx.emit(NOTES_EVENT, &json!({ "text": text })).await {
                Ok(_) if text.is_empty() => ToolOutput::ok(crate::words::NOTES_CLEARED),
                Ok(_) => ToolOutput::ok(crate::words::NOTES_KEPT),
                Err(e) => ToolOutput::error(crate::words::notes_not_saved(&e.to_string())),
            }
        })
    }
}

/// The notes as the latest `work.notes` body holds them; `None` when empty.
pub fn notes_text(body: &Value) -> Option<String> {
    let t = body.get("text").and_then(Value::as_str)?.trim();
    (!t.is_empty()).then(|| t.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::setup;

    #[tokio::test]
    async fn each_call_keeps_the_whole_notes_as_an_event() {
        let s = setup("tools-notes", 1).await;
        let (ctx, _stop) = s.ctx("n1");
        let out = WorkNotes
            .run(
                json!({ "notes": "- [ ] 讀設定\n- [ ] 改測試" }),
                ctx.clone(),
            )
            .await;
        assert!(!out.is_error, "{}", out.text);
        let out = WorkNotes.run(json!({ "notes": "" }), ctx.clone()).await;
        assert_eq!(out.text, crate::words::NOTES_CLEARED);
        let kept = s.bodies(NOTES_EVENT).await;
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0]["text"], "- [ ] 讀設定\n- [ ] 改測試");
        assert_eq!(notes_text(&kept[1]), None, "cleared");
        let long = "字".repeat(MAX_CHARS + 1);
        let out = WorkNotes.run(json!({ "notes": long }), ctx.clone()).await;
        assert!(out.is_error && out.text.contains("最多"), "{}", out.text);
        let out = WorkNotes.run(json!({}), ctx).await;
        assert!(out.is_error && out.text.contains("notes"), "{}", out.text);
        assert_eq!(s.bodies(NOTES_EVENT).await.len(), 2, "nothing written");
    }

    #[test]
    fn one_purpose_line_and_three_to_six_notes() {
        assert!(!WorkNotes.description().contains('\n'));
        assert!((3..=6).contains(&WorkNotes.notes().len()));
    }

    #[test]
    fn empty_notes_are_none() {
        assert_eq!(notes_text(&json!({ "text": "  " })), None);
        assert_eq!(notes_text(&json!({})), None);
        assert_eq!(
            notes_text(&json!({ "text": "- [ ] 讀檔\n" })).as_deref(),
            Some("- [ ] 讀檔")
        );
    }
}
