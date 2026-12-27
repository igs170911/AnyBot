//! A tool that stands in front of another. The permits, the notes, the Bot's own desktops and the hold of the
//! screen each wrap a tool; what they do not change is passed on here, once for all of them, so none can leave
//! a method of [`Tool`] out (12-11: four wrappers had each dropped `one_at_a_time`).

use serde_json::Value;

use crate::{BoxFuture, Note, Tool, ToolContext, ToolOutput};

/// A [`Tool`] that is `inner` in everything but running it (and its text, when it has one of its own).
pub trait Wraps: Send + Sync {
    /// The tool behind this one.
    fn inner(&self) -> &dyn Tool;
    /// A description of its own with the notes already in it, in place of the inner tool's.
    fn text(&self) -> Option<&str> {
        None
    }
    /// Run it: this wrapper's own work, and the inner tool when it comes to that.
    fn run_wrapped(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput>;
}

// `scripts/check-tool-wrappers.mjs` refuses a method of `Tool` that is not named here
impl<W: Wraps> Tool for W {
    fn name(&self) -> &str {
        self.inner().name()
    }
    fn description(&self) -> &str {
        self.text().unwrap_or_else(|| self.inner().description())
    }
    fn notes(&self) -> &[Note] {
        if self.text().is_some() {
            return &[];
        }
        self.inner().notes()
    }
    fn schema(&self) -> Value {
        self.inner().schema()
    }
    fn category(&self) -> Option<&str> {
        self.inner().category()
    }
    fn kind(&self) -> Option<&'static str> {
        self.inner().kind()
    }
    fn ready(&self) -> bool {
        self.inner().ready()
    }
    fn items_field(&self, args: &Value) -> Option<&'static str> {
        self.inner().items_field(args)
    }
    fn one_at_a_time(&self) -> bool {
        self.inner().one_at_a_time()
    }
    fn turn_ended(&self, bot: i64, thread: i64, turn: i64) -> BoxFuture<'_, ()> {
        self.inner().turn_ended(bot, thread, turn)
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        self.run_wrapped(args, ctx)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicI64, Ordering};

    use serde_json::json;

    use super::*;

    /// The turn the inner tool was last told is over.
    static ENDED: AtomicI64 = AtomicI64::new(0);

    const NOTES: &[Note] = &[Note::plain("worth knowing")];

    /// A tool that answers every question otherwise than the trait's defaults.
    struct Inner;

    impl Tool for Inner {
        fn name(&self) -> &str {
            "inner"
        }
        fn description(&self) -> &str {
            "its own words"
        }
        fn notes(&self) -> &[Note] {
            NOTES
        }
        fn schema(&self) -> Value {
            json!({ "type": "object" })
        }
        fn category(&self) -> Option<&str> {
            Some("screen")
        }
        fn kind(&self) -> Option<&'static str> {
            Some("run")
        }
        fn ready(&self) -> bool {
            false
        }
        fn items_field(&self, _args: &Value) -> Option<&'static str> {
            Some("steps")
        }
        fn one_at_a_time(&self) -> bool {
            true
        }
        fn run(&self, _args: Value, _ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
            Box::pin(async { ToolOutput::ok("inner") })
        }
        fn turn_ended(&self, _bot: i64, _thread: i64, turn: i64) -> BoxFuture<'_, ()> {
            ENDED.store(turn, Ordering::Relaxed);
            Box::pin(async {})
        }
    }

    struct Outer(Option<String>);

    impl Wraps for Outer {
        fn inner(&self) -> &dyn Tool {
            &Inner
        }
        fn text(&self) -> Option<&str> {
            self.0.as_deref()
        }
        fn run_wrapped(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
            Inner.run(args, ctx)
        }
    }

    #[test]
    fn a_wrapper_answers_everything_as_the_tool_behind_it() {
        let w = Outer(None);
        assert_eq!((w.name(), w.description()), ("inner", "its own words"));
        assert_eq!(w.notes(), NOTES);
        assert_eq!(w.schema(), json!({ "type": "object" }));
        assert_eq!((w.category(), w.kind()), (Some("screen"), Some("run")));
        assert!(!w.ready() && w.one_at_a_time());
        assert_eq!(w.items_field(&Value::Null), Some("steps"));
    }

    #[tokio::test]
    async fn the_end_of_a_turn_reaches_the_tool_behind_it() {
        Outer(None).turn_ended(1, 2, 3).await;
        assert_eq!(ENDED.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn a_text_of_its_own_takes_the_place_of_the_description_and_the_notes() {
        let w = Outer(Some("written out".to_owned()));
        assert_eq!(w.description(), "written out");
        assert!(w.notes().is_empty());
        assert_eq!(w.name(), "inner");
    }
}
