//! Reading the changes for `/review`, marking lines of them, and what is listed.

use anybot_tools::Permit;
use proptest::prelude::*;

use super::super::tests::{Rig, rig};
use super::*;

fn ctx(r: &Rig) -> ToolContext {
    ToolContext {
        db: r.keeper.db.clone(),
        bot_id: 1,
        thread_id: r.thread,
        turn_id: 2,
        step: 1,
        call_id: "c".into(),
        stop: tokio::sync::watch::channel(false).1,
        permit: Permit::unchecked(),
        sees: false,
        more: None,
    }
}

struct HideEnv;

impl Hide for HideEnv {
    fn hidden(&self, _: i64, path: &std::path::Path) -> bool {
        path.is_absolute() && path.ends_with(".env")
    }
}

async fn call(r: &Rig, tool: usize, args: Value) -> ToolOutput {
    let tools = r.keeper.review_tools(Arc::new(HideEnv));
    tools[tool].run(args, ctx(r)).await
}

async fn mark(r: &Rig, line: u32, gone: bool, text: &str) -> ToolOutput {
    let args = json!({ "path": "a.txt", "line": line, "gone": gone, "text": text });
    call(r, 1, args).await
}

async fn start(r: &Rig) {
    r.keeper.write(r.thread, STARTED, json!({})).await.unwrap();
}

async fn changed(name: &str) -> Rig {
    let r = rig(name, "").await;
    let at = r.dir.join("a.txt");
    let lines = |second: &str| {
        let rest: Vec<String> = (3..=30).map(|n| format!("line {n}")).collect();
        format!("line 1\n{second}\n{}\n", rest.join("\n"))
    };
    std::fs::write(&at, lines("old")).unwrap();
    r.turn(|| std::fs::write(&at, lines("new")).unwrap()).await;
    start(&r).await;
    r
}

#[tokio::test]
async fn the_changes_are_read_with_the_numbers_a_mark_names() {
    let r = changed("review-read").await;
    let all = call(&r, 0, json!({})).await;
    assert!(!all.is_error, "{}", all.text);
    assert!(
        all.text
            .contains("    2 - old\n    2 + new\n    3   line 3"),
        "{}",
        all.text
    );
    let one = call(&r, 0, json!({ "path": "./a.txt" })).await;
    assert!(one.text.starts_with("## a.txt"));
    let none = call(&r, 0, json!({ "path": "b.txt" })).await;
    assert!(none.is_error && none.text.contains("a.txt"));

    let r = rig("review-nothing", "").await;
    let said = call(&r, 0, json!({})).await;
    assert_eq!(
        (said.is_error, said.text.as_str()),
        (false, words::NO_CHANGES)
    );
}

// INV-review-1
#[tokio::test]
async fn a_file_the_bot_may_not_read_is_not_in_the_changes_it_reads() {
    let r = rig("review-hidden", "").await;
    let at = |name: &str| r.dir.join(name);
    let long: String = (0..30).map(|n| format!("KEY_{n}=secret\n")).collect();
    std::fs::create_dir_all(at("moved")).unwrap();
    std::fs::write(at("moved/.env"), &long).unwrap();
    r.turn(|| {
        std::fs::write(at(".env"), "TOKEN=secret\n").unwrap();
        std::fs::rename(at("moved/.env"), at("moved/plain.txt")).unwrap();
        std::fs::write(at("a.txt"), "hello\n").unwrap();
    })
    .await;
    start(&r).await;
    // the person sees all of them
    let all = r.keeper.changes(r.thread, Since::Start).await.unwrap();
    assert_eq!(all.files.len(), 3, "{all:?}");
    let said = call(&r, 0, json!({})).await.text;
    assert!(said.contains("hello") && !said.contains("secret"), "{said}");
    for name in [".env", "moved/plain.txt"] {
        let one = call(&r, 0, json!({ "path": name })).await;
        assert!(one.is_error && !one.text.contains("secret"), "{}", one.text);
        let args = json!({ "path": name, "line": 1, "text": "x" });
        assert!(call(&r, 1, args).await.is_error);
    }
}

// INV-review-2
#[tokio::test]
async fn a_mark_is_on_a_line_of_the_changes_or_it_is_refused() {
    let r = changed("review-mark").await;
    assert!(!mark(&r, 2, false, " wrong ").await.is_error);
    assert!(!mark(&r, 2, true, "was needed").await.is_error);
    // not near the change; not a line that is gone; nothing said
    assert!(mark(&r, 20, false, "x").await.text.contains('2'));
    assert!(mark(&r, 3, true, "x").await.is_error);
    assert!(mark(&r, 2, false, " ").await.is_error);
    let got = r.keeper.review(r.thread).await.unwrap();
    let brief: Vec<_> = got
        .iter()
        .map(|m| (m.gone, m.code.as_str(), m.text.as_str()))
        .collect();
    assert_eq!(
        brief,
        [(false, "new", "wrong"), (true, "old", "was needed")]
    );
}

// INV-review-2
#[tokio::test]
async fn a_new_review_starts_empty_and_a_mark_put_away_stays_away() {
    let r = changed("review-list").await;
    mark(&r, 2, false, "one").await;
    mark(&r, 1, false, "two").await;
    mark(&r, 2, false, "one, better").await;
    let texts = async || -> Vec<String> {
        let got = r.keeper.review(r.thread).await.unwrap();
        got.into_iter().map(|m| m.text).collect()
    };
    assert_eq!(texts().await, ["two", "one, better"]);
    let first = r.keeper.review(r.thread).await.unwrap()[0].seq;
    r.keeper.drop_mark(r.thread, first).await.unwrap();
    // of another conversation, or no mark at all
    r.keeper.drop_mark(r.thread, 1).await.unwrap();
    assert_eq!(texts().await, ["one, better"]);
    start(&r).await;
    assert!(texts().await.is_empty());
}

proptest! {
    // INV-review-2
    #[test]
    fn every_line_keeps_its_words_and_counts_in_its_own_file(
        parts in prop::collection::vec(
            (prop_oneof![Just(' '), Just('+'), Just('-')], "(@@ -1 \\+1 @@|[-+ \\\\]?[a-z字]{0,4})"),
            1..30,
        ),
        from in 1u32..40,
    ) {
        let raw: String = parts.iter().map(|(sign, text)| format!("{sign}{text}\n")).collect();
        let patch = format!("@@ -{from},9 +{from},9 @@ fn x()\n{raw}");
        let got = lines(&patch)
            .into_iter()
            .filter(|l| l.side != Side::Gap)
            .collect::<Vec<_>>();
        prop_assert_eq!(got.len(), parts.len());
        for (l, (sign, text)) in got.iter().zip(&parts) {
            prop_assert_eq!(l.text, text);
            prop_assert_eq!(l.side == Side::Old, *sign == '-');
        }
        // the lines of one file count up by one
        for gone in [true, false] {
            let nos: Vec<u32> = got.iter().filter(|l| (l.side == Side::Old) == gone && l.side != Side::Same).map(|l| l.no).collect();
            prop_assert!(nos.windows(2).all(|w| w[0] < w[1]));
        }
        let now: Vec<u32> = got.iter().filter(|l| l.side != Side::Old).map(|l| l.no).collect();
        prop_assert!(now.iter().enumerate().all(|(i, no)| *no == from + u32::try_from(i).unwrap()));
    }
}
