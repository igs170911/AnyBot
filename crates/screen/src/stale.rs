//! Element numbers are tied to the look they came from (#685, the idea of agent-desktop's refs): when the screen
//! changed so much that the numbered element is gone, or the number is now another element (its role or text
//! differs), the action is refused and the fresh list comes back, instead of clicking whatever is at that number.

use serde_json::Value;

use crate::act::int;
use crate::post_words::stale_number;
use crate::report::element_lines;
use crate::screen::Seen;
use crate::table::{Numbered, View};

fn label(e: &Numbered) -> &str {
    if e.el.name.trim().is_empty() {
        &e.el.role
    } else {
        &e.el.name
    }
}

/// `Err` with the fresh list when a number the arguments name (`id`, `to_id`) was an element in `before` (what the Bot
/// was last given) and is not the same element in `seen`. Numbers that were never given are left to the caller.
pub(crate) fn check(before: &View, seen: &Seen, args: &Value) -> Result<(), String> {
    for key in ["id", "to_id"] {
        let Some(n) = int(args, key).and_then(|n| u32::try_from(n).ok()) else {
            continue;
        };
        let Some(old) = before.by_number(n) else {
            continue;
        };
        let now = seen.view.by_number(n);
        let same = now.is_some_and(|e| e.el.role == old.el.role && e.el.name == old.el.name);
        if !same {
            let why = stale_number(n, label(old), now.map(label));
            return Err(format!("{why}\n{}", element_lines(seen)));
        }
    }
    Ok(())
}
