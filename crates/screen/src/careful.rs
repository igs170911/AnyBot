//! After an action of a Bot failed, what it does next was chosen for a screen that is not there: nothing is typed or
//! entered until it looked again, or another action worked (INV-post-4). On 12-30 `ctrl+l` was refused for a wrong
//! parameter, and the address typed next went into a reply box and was posted.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};

use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput, Wraps};
use serde_json::Value;

use crate::act::text;
use crate::post_words as pw;
use crate::posting::whole::{Way, paste_key};
use crate::screen::Screen;

/// The Bots whose last action failed.
#[derive(Default)]
pub(crate) struct Failures(Mutex<HashSet<i64>>);

/// Whether `args` say by number or name which field the words are for: it is looked for on the screen as it is now. A
/// point says nothing of what is there, and where no element is read the words go to whatever has the focus.
fn names_a_field(args: &Value) -> bool {
    let any = |keys: &[&str]| keys.iter().any(|k| args.get(*k).is_some());
    any(&["id", "name", "to_id", "to_name"]) && !any(&["x", "to_x"])
}

impl Failures {
    fn all(&self) -> std::sync::MutexGuard<'_, HashSet<i64>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// An action of `bot` worked, or it looked.
    pub(crate) fn mend(&self, bot: i64) {
        self.all().remove(&bot);
    }

    /// `Err` when `action` types or enters something wherever the focus is and the action of `bot` before it failed.
    pub(crate) fn check(&self, bot: i64, action: &str, args: &Value) -> Result<(), String> {
        let blindly = match action {
            "type" => !names_a_field(args),
            "key" => text(args, "key").is_some_and(|k| Way::of_key(k).is_some() || paste_key(k)),
            _ => false,
        };
        if blindly && self.all().contains(&bot) {
            return Err(pw::AFTER_FAILURE.to_owned());
        }
        Ok(())
    }

    /// What a call gave: `looks` when it only looked.
    fn note(&self, bot: i64, looks: bool, out: &ToolOutput) {
        if !out.is_error {
            self.mend(bot);
        } else if !looks {
            self.all().insert(bot);
        }
    }
}

/// The `computer` tool with its failures remembered, also of a call that is refused before it gets to the tool.
pub(crate) struct Careful {
    pub(crate) tool: Arc<dyn Tool>,
    pub(crate) screen: Screen,
}

impl Wraps for Careful {
    fn inner(&self) -> &dyn Tool {
        self.tool.as_ref()
    }
    fn run_wrapped(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            let bot = ctx.bot_id;
            let looks = matches!(text(&args, "action"), Some("screenshot" | "zoom" | "wait"));
            let out = self.tool.run(args, ctx).await;
            self.screen.failures().note(bot, looks, &out);
            out
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // INV-post-4
    #[test]
    fn a_failure_holds_back_what_goes_wherever_the_focus_is_and_a_failed_look_changes_nothing() {
        let f = Failures::default();
        let words = json!({"text": "hi"});
        assert!(f.check(1, "type", &words).is_ok());
        f.note(1, true, &ToolOutput::error("no picture"));
        assert!(f.check(1, "type", &words).is_ok());
        f.note(1, false, &ToolOutput::error("no such key"));
        for (args, held) in [
            (words.clone(), true),
            (json!({"text": "hi", "x": 3, "y": 4}), true),
            (json!({"text": "hi", "name": "Reply", "x": 3, "y": 4}), true),
            (json!({"text": "hi", "name": "Reply"}), false),
            (json!({"text": "hi", "to_id": 3}), false),
        ] {
            assert_eq!(f.check(1, "type", &args).is_err(), held, "{args}");
        }
        for (key, held) in [
            ("Return", true),
            ("ctrl+Enter", true),
            ("space", true),
            ("ctrl+v", true),
            ("ctrl+l", false),
            ("Escape", false),
        ] {
            let args = json!({"key": key});
            assert_eq!(f.check(1, "key", &args).is_err(), held, "{key}");
        }
        assert!(f.check(1, "click", &json!({"id": 3})).is_ok());
        assert!(f.check(2, "type", &words).is_ok(), "another Bot");
        // a look that failed is no look
        f.note(1, true, &ToolOutput::error("no picture"));
        assert!(f.check(1, "type", &words).is_err());
        f.note(1, true, &ToolOutput::ok("a look"));
        assert!(f.check(1, "type", &words).is_ok());
    }
}
