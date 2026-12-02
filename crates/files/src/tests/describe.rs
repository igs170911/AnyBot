//! The tool descriptions: what they name, and that a Bot never reads about a tool it lacks.

use std::sync::Arc;

use anybot_tools::{BoxFuture, Gate, GateCall, Tool, Toolbox, Verdict};

use super::rig::rig;

/// Whether `text` names the tool `name` (not as part of a longer name).
fn names(text: &str, name: &str) -> bool {
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.match_indices(name).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + name.len()..].chars().next();
        !before.is_some_and(ident) && !after.is_some_and(ident)
    })
}

fn every_tool(files: &crate::Files) -> Vec<Arc<dyn Tool>> {
    let mut all = anybot_tools::builtin_tools();
    all.extend(files.tools());
    all
}

#[tokio::test]
async fn a_note_lists_every_other_tool_it_names() {
    let r = rig("desc-names").await;
    let all = every_tool(&r.files);
    let tool_names: Vec<String> = all.iter().map(|t| t.name().to_owned()).collect();
    for t in &all {
        // a parameter of its own may share a tool's name (terminal's `wait`)
        let own = t.schema()["properties"].clone();
        let others = tool_names
            .iter()
            .filter(|n| *n != t.name() && own.get(n.as_str()).is_none());
        for other in others {
            assert!(
                !names(t.description(), other),
                "{}: the first line names {other}",
                t.name()
            );
            for n in t.notes() {
                if names(n.text, other) {
                    assert!(
                        n.needs.contains(&other.as_str()),
                        "{}: {}",
                        t.name(),
                        n.text
                    );
                }
            }
        }
        for n in t.notes() {
            for need in n.needs {
                assert!(
                    names(n.text, need),
                    "{}: needs {need} it does not name",
                    t.name()
                );
            }
        }
    }
}

#[tokio::test]
async fn the_file_tools_have_a_purpose_line_and_three_to_six_notes() {
    let r = rig("desc-count").await;
    for t in r.files.tools() {
        let n = t.notes().len();
        assert!(!t.description().contains('\n'), "{}", t.name());
        assert!((2..=6).contains(&n), "{}: {n} notes", t.name());
        if ["read_file", "edit_file", "search", "shell", "terminal"].contains(&t.name()) {
            assert!(n >= 3, "{}: {n} notes", t.name());
        }
    }
}

struct Hides(&'static str);

impl Gate for Hides {
    fn check<'a>(&'a self, _c: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Deny("no".into()) })
    }
    fn hides(&self, _bot: i64, tool: &str) -> bool {
        tool == self.0
    }
}

async fn shown(r: &super::rig::Rig, hidden: &'static str) -> Vec<(String, String)> {
    let b = Toolbox::default()
        .with_gate(Arc::new(Hides(hidden)))
        .with_tools(r.files.tools());
    b.offered(&r.db, r.bot)
        .await
        .iter()
        .map(|t| (t.name().to_owned(), t.description().to_owned()))
        .collect()
}

#[tokio::test]
async fn a_bot_without_terminal_never_reads_about_it() {
    let r = rig("desc-terminal").await;
    let target = anybot_store::Target::Bot(r.bot);
    r.db.set_setting("bot.tools.files", target, true.into(), "test")
        .await
        .unwrap();
    let with = shown(&r, "nothing").await;
    let shell = &with.iter().find(|(n, _)| n == "shell").unwrap().1;
    assert!(names(shell, "terminal"), "{shell}");
    assert!(shell.starts_with(crate::words::SHELL), "{shell}");
    assert!(shell.contains("\n- "), "{shell}");
    let without = shown(&r, "terminal").await;
    assert!(without.iter().all(|(n, _)| n != "terminal"));
    for (name, text) in &without {
        assert!(!names(text, "terminal"), "{name}: {text}");
    }
    let shell = &without.iter().find(|(n, _)| n == "shell").unwrap().1;
    assert!(names(shell, "read_result"), "{shell}");
}

// FR-act-4
#[tokio::test]
async fn every_files_tool_says_what_it_does_to_the_world() {
    let r = rig("desc-kinds").await;
    for t in r.files.tools() {
        let kind = t.kind();
        assert!(
            matches!(kind, Some("read" | "write" | "run" | "send")),
            "{} has kind {kind:?}",
            t.name()
        );
    }
    let kind_of = |name: &str| {
        r.files
            .tools()
            .into_iter()
            .find(|t| t.name() == name)
            .and_then(|t| t.kind())
    };
    assert_eq!(kind_of("read_result"), Some("read"));
    assert_eq!(kind_of("edit_file"), Some("write"));
    assert_eq!(kind_of("shell"), Some("run"));
    assert_eq!(kind_of("send_file"), Some("send"));
}
