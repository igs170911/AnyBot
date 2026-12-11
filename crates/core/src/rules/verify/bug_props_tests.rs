//! Property tests for the fixed "changed but never checked" rule (#689).

use super::{Run, unverified};
use proptest::prelude::*;

fn run() -> impl Strategy<Value = Run> {
    (
        prop_oneof![
            Just(("shell", None)),
            Just(("terminal", None)),
            Just(("edit_file", None)),
            Just(("read_file", None)),
            Just(("list_dir", None)),
            Just(("browser", Some("click"))),
            Just(("browser", Some("read"))),
            Just(("computer", Some("type"))),
            Just(("computer", Some("screenshot"))),
            Just(("other_tool", None)),
        ],
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(|((name, action), ok, pictured)| Run {
            name: name.to_owned(),
            action: action.map(str::to_owned),
            ok,
            pictured: pictured && name == "computer",
        })
}

fn is_change(r: &Run) -> bool {
    matches!(
        (r.name.as_str(), r.action.as_deref()),
        ("edit_file", _) | ("browser", Some("click")) | ("computer", Some("type"))
    )
}

fn is_check(r: &Run) -> bool {
    r.pictured
        || matches!(
            r.name.as_str(),
            "shell" | "terminal" | "read_file" | "list_dir"
        )
        || matches!(
            (r.name.as_str(), r.action.as_deref()),
            ("browser", Some("read")) | ("computer", Some("screenshot"))
        )
}

proptest! {
    // bug: cad8e2a6
    #[test]
    fn a_turn_is_unverified_exactly_when_its_last_working_change_has_no_working_check_after_it(
        runs in proptest::collection::vec(run(), 0..8),
    ) {
        let ok: Vec<&Run> = runs.iter().filter(|r| r.ok).collect();
        let last = ok.iter().rposition(|r| is_change(r));
        // a step on the screen that came back with its picture is its own look (#697)
        let want = last.is_some_and(|i| !ok[i].pictured && !ok[i + 1..].iter().any(|r| is_check(r)));
        prop_assert_eq!(unverified(&runs, "done"), want, "{:?}", runs);
    }

    // bug: cad8e2a6
    #[test]
    fn commands_alone_never_count_as_changing_anything(n in 0usize..5, terminal in any::<bool>(), ok in any::<bool>()) {
        let name = if terminal { "terminal" } else { "shell" };
        let runs: Vec<Run> = (0..n)
            .map(|_| Run { name: name.to_owned(), action: None, ok, pictured: false })
            .collect();
        prop_assert!(!unverified(&runs, "done"));
    }
}
