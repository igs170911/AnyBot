//! The chat API's types as TypeScript, for `web/src/lib/generated/api.ts`:
//! written from the Rust structs, so the web does not keep its own copy.

use ts_rs::TS;

use crate::projection::{
    AskedBy, Card, GoalVerdict, Item, LoopView, QueuedItem, ResumeTool, Status, StepItem, TurnError,
};
use crate::{ForkInfo, MessagesPage};

/// Types the generated file takes from the web's own code or the event file
/// (shapes the server builds as JSON, not as Rust structs).
const HEADER: &str = "// Generated from the Rust types in crates/agent by `make gen-types`. Do not edit.\n\
import type { AttachmentInfo, MarginNote, MemoryUse, StepDetail, ToolState } from \"../chatTypes\";\n\
import type { GateAskedBody } from \"./events\";\n\n";

/// The whole generated file.
pub fn api_ts() -> String {
    let decls = [
        Status::decl(),
        TurnError::decl(),
        ResumeTool::decl(),
        StepItem::decl(),
        Card::decl(),
        GoalVerdict::decl(),
        LoopView::decl(),
        AskedBy::decl(),
        Item::decl(),
        QueuedItem::decl(),
        ForkInfo::decl(),
        MessagesPage::decl(),
    ];
    let mut out = String::from(HEADER);
    for d in decls {
        out.push_str("export ");
        // ids, seqs and times are well inside a JavaScript number
        out.push_str(&d.replace("bigint", "number"));
        out.push_str("\n\n");
    }
    out.truncate(out.trim_end().len());
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_names_every_type_with_the_webs_names() {
        let ts = api_ts();
        for name in [
            "TurnStatus",
            "ChatItem",
            "StepLine",
            "LoopCard",
            "QueuedMessage",
            "MessagesPage",
        ] {
            assert!(
                ts.contains(&format!("export type {name} =")),
                "{name}\n{ts}"
            );
        }
        assert!(!ts.contains("bigint"));
        assert!(ts.contains("GateAskedBody"));
    }
}
