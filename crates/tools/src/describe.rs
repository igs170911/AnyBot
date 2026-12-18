//! What the model reads about a tool: one line on what it is for, then the
//! things worth knowing, each shown only when every other tool it names is
//! offered to this Bot too (a Bot without `terminal` never reads about it).

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::Value;

use crate::{BoxFuture, Tool, ToolContext, ToolOutput};

/// One thing worth knowing about a tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note {
    /// The other tools the text names; the note is left out unless all are offered.
    pub needs: &'static [&'static str],
    /// The text.
    pub text: &'static str,
}

impl Note {
    /// A note that names no other tool.
    pub const fn plain(text: &'static str) -> Self {
        Self { needs: &[], text }
    }

    /// A note that names the tools in `needs`.
    pub const fn with(needs: &'static [&'static str], text: &'static str) -> Self {
        Self { needs, text }
    }
}

/// `purpose`, then each note whose tools `has` all, one per line.
pub fn render(purpose: &str, notes: &[Note], has: impl Fn(&str) -> bool) -> String {
    let mut out = purpose.to_owned();
    for n in notes.iter().filter(|n| n.needs.iter().all(|t| has(t))) {
        out.push_str("\n- ");
        out.push_str(n.text);
    }
    out
}

/// `tool` with its description written for the tools offered next to it.
struct Shown {
    tool: Arc<dyn Tool>,
    text: String,
}

impl Tool for Shown {
    fn name(&self) -> &str {
        self.tool.name()
    }
    fn description(&self) -> &str {
        &self.text
    }
    // already written into the description
    fn notes(&self) -> &[Note] {
        &[]
    }
    fn schema(&self) -> Value {
        self.tool.schema()
    }
    fn category(&self) -> Option<&str> {
        self.tool.category()
    }
    fn kind(&self) -> Option<&'static str> {
        self.tool.kind()
    }
    fn ready(&self) -> bool {
        self.tool.ready()
    }
    fn one_at_a_time(&self) -> bool {
        self.tool.one_at_a_time()
    }
    fn items_field(&self, args: &Value) -> Option<&'static str> {
        self.tool.items_field(args)
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        self.tool.run(args, ctx)
    }
}

/// Every tool of `offered` with its notes filled in for this very list.
pub(crate) fn for_offered(offered: Vec<Arc<dyn Tool>>) -> Vec<Arc<dyn Tool>> {
    let names: HashSet<String> = offered.iter().map(|t| t.name().to_owned()).collect();
    offered
        .into_iter()
        .map(|tool| {
            if tool.notes().is_empty() {
                return tool;
            }
            let text = render(tool.description(), tool.notes(), |n| names.contains(n));
            Arc::new(Shown { tool, text }) as Arc<dyn Tool>
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTES: &[Note] = &[
        Note::plain("a"),
        Note::with(&["terminal"], "b terminal"),
        Note::with(&["terminal", "read_result"], "c"),
    ];

    #[test]
    fn a_note_needs_every_tool_it_names() {
        let all = render("p", NOTES, |_| true);
        assert_eq!(all, "p\n- a\n- b terminal\n- c");
        let some = render("p", NOTES, |n| n == "terminal");
        assert_eq!(some, "p\n- a\n- b terminal");
        assert_eq!(render("p", NOTES, |_| false), "p\n- a");
        assert_eq!(render("p", &[], |_| true), "p");
    }

    struct WithNotes;

    impl Tool for WithNotes {
        fn name(&self) -> &str {
            "w"
        }
        fn description(&self) -> &str {
            "d"
        }
        fn notes(&self) -> &[Note] {
            NOTES
        }
        fn schema(&self) -> Value {
            serde_json::json!({})
        }
        fn items_field(&self, _args: &Value) -> Option<&'static str> {
            Some("steps")
        }
        fn run(&self, _a: Value, _c: crate::ToolContext) -> BoxFuture<'_, crate::ToolOutput> {
            Box::pin(async { crate::ToolOutput::ok("") })
        }
    }

    #[test]
    fn a_tool_shown_with_its_notes_keeps_the_items_field() {
        let shown = for_offered(vec![Arc::new(WithNotes)]);
        assert!(shown[0].description().contains("- a"));
        assert_eq!(shown[0].items_field(&Value::Null), Some("steps"));
    }
}
