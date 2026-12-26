//! Tests of the tool steps, cards and resume list a turn shows, projected from its events.

use anybot_store::Event;
use serde_json::{Value, json};

use super::{Card, LoopView, ResumeTool, StepItem};
use crate::projection::{Item, project};
use crate::test_support::ev;

fn stored(seq: u64, kind: &str, body: &Value) -> Event {
    Event {
        seq,
        at_ms: 1000,
        data: ev(1, Some(1), kind, body),
    }
}

/// The loop view of the turn made by `events` (a turn start is added in front).
fn view(events: Vec<(&str, Value)>) -> LoopView {
    let mut all = vec![stored(1, "turn.started", &json!({"model": "m"}))];
    for (i, (kind, body)) in events.into_iter().enumerate() {
        all.push(stored(2 + i as u64, kind, &body));
    }
    let items = project(&all);
    match items.into_iter().find(|i| matches!(i, Item::Bot { .. })) {
        Some(Item::Bot { looped, .. }) => *looped,
        other => unreachable!("{other:?}"),
    }
}

fn call(id: &str, name: &str) -> (&'static str, Value) {
    (
        "tool.call",
        json!({"id": id, "name": name, "args": {"command": "ls"}}),
    )
}

fn step<'a>(v: &'a LoopView, id: &str) -> &'a StepItem {
    v.steps.iter().find(|s| s.id == id).unwrap()
}

#[test]
fn a_call_is_a_waiting_step_with_its_arguments_and_the_seq_of_its_event() {
    let v = view(vec![call("c1", "shell")]);
    let s = step(&v, "c1");
    assert_eq!(
        (s.name.as_str(), s.state.as_str(), s.seq),
        ("shell", "waiting", 2)
    );
    assert_eq!(s.args, json!({"command": "ls"}));
    assert!(
        s.result.is_none()
            && s.decision.is_none()
            && s.live.is_none()
            && s.detail.is_none()
            && s.duration_ms.is_none()
    );
}

#[test]
fn a_call_without_arguments_has_null_ones() {
    let v = view(vec![("tool.call", json!({"id": "c1", "name": "now"}))]);
    assert_eq!(step(&v, "c1").args, Value::Null);
}

#[test]
fn started_makes_a_step_running_and_progress_shows_the_output_so_far() {
    let v = view(vec![
        call("c1", "shell"),
        ("tool.started", json!({"id": "c1"})),
        ("tool.progress", json!({"id": "c1", "text": "half"})),
        ("tool.progress", json!({"id": "c1", "text": "half done"})),
    ]);
    let s = step(&v, "c1");
    assert_eq!(
        (s.state.as_str(), s.live.as_deref()),
        ("running", Some("half done"))
    );
}

// NFR-loop-6
#[test]
fn finished_sets_the_outcome_result_detail_and_time_and_clears_the_live_text() {
    let v = view(vec![
        call("c1", "edit_file"),
        ("tool.progress", json!({"id": "c1", "text": "…"})),
        (
            "tool.finished",
            json!({"id": "c1", "outcome": "failed", "text": "no such file",
            "detail": {"kind": "diff"}, "duration_ms": 42}),
        ),
    ]);
    let s = step(&v, "c1");
    assert_eq!(s.state, "failed");
    assert_eq!(s.result.as_deref(), Some("no such file"));
    assert_eq!(s.detail, Some(json!({"kind": "diff"})));
    assert_eq!(s.duration_ms, Some(42));
    assert!(s.live.is_none());
}

#[test]
fn events_for_a_call_nobody_named_change_nothing() {
    let v = view(vec![
        call("c1", "shell"),
        ("tool.started", json!({"id": "zzz"})),
        ("tool.progress", json!({"id": "zzz", "text": "x"})),
        (
            "tool.finished",
            json!({"id": "zzz", "outcome": "done", "text": "x"}),
        ),
    ]);
    assert_eq!(v.steps.len(), 1);
    assert_eq!(step(&v, "c1").state, "waiting");
}

#[test]
fn several_calls_keep_their_own_states_in_order() {
    let v = view(vec![
        call("a", "one"),
        call("b", "two"),
        (
            "tool.finished",
            json!({"id": "b", "outcome": "done", "text": "B"}),
        ),
    ]);
    assert_eq!(
        v.steps.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["a", "b"]
    );
    assert_eq!(
        (step(&v, "a").state.as_str(), step(&v, "b").state.as_str()),
        ("waiting", "done")
    );
}

#[test]
fn the_gate_asking_shows_an_approval_card_and_the_answer_removes_it_and_is_remembered() {
    let asked = json!({"id": "c1", "tool": "shell", "shown": "make"});
    let v = view(vec![call("c1", "shell"), ("gate.asked", asked.clone())]);
    assert_eq!(v.card, Some(Card::Approve(asked)));
    let v = view(vec![
        call("c1", "shell"),
        ("gate.asked", json!({"id": "c1"})),
        ("gate.answered", json!({"id": "c1", "choice": "allow_once"})),
    ]);
    assert_eq!(v.card, None);
    assert_eq!(step(&v, "c1").decision.as_deref(), Some("allow_once"));
}

#[test]
fn the_step_limit_pauses_with_a_limit_card_and_resolving_removes_it() {
    let v = view(vec![(
        "loop.paused",
        json!({"kind": "limit", "steps": 25, "limit": 25}),
    )]);
    assert_eq!(
        v.card,
        Some(Card::Limit {
            steps: 25,
            limit: 25
        })
    );
    let v = view(vec![
        (
            "loop.paused",
            json!({"kind": "limit", "steps": 25, "limit": 25}),
        ),
        ("loop.resolved", json!({})),
    ]);
    assert_eq!(v.card, None);
}

// #670: a step handed to the person says which picture to open
#[test]
fn a_handed_over_step_carries_the_picture_to_open() {
    let v = view(vec![(
        "loop.paused",
        json!({"kind": "ask", "id": "h1", "question": "q", "choices": [], "deadline_ms": 9, "show": "browser"}),
    )]);
    assert_eq!(
        v.card,
        Some(Card::Ask {
            id: "h1".into(),
            question: "q".into(),
            choices: vec![],
            deadline_ms: 9,
            show: Some("browser".into()),
        })
    );
}

#[test]
fn a_stuck_pause_carries_what_the_bot_tried_and_needs() {
    let v = view(vec![(
        "loop.paused",
        json!({
        "kind": "stuck", "reason": "same_call", "summary": "s", "tried": "t", "why": "w",
        "methods": ["a", 5, "b"], "need": "n"}),
    )]);
    assert_eq!(
        v.card,
        Some(Card::Stuck {
            reason: "same_call".into(),
            summary: "s".into(),
            tried: "t".into(),
            why: "w".into(),
            methods: vec!["a".into(), "b".into()],
            need: "n".into(),
        })
    );
}

#[test]
fn a_stuck_card_with_missing_fields_is_filled_with_empty_ones() {
    let v = view(vec![("loop.paused", json!({"kind": "stuck"}))]);
    let Some(Card::Stuck {
        reason,
        methods,
        need,
        ..
    }) = v.card
    else {
        panic!("no stuck card");
    };
    assert!(reason.is_empty() && methods.is_empty() && need.is_empty());
}

#[test]
fn a_pause_of_an_unknown_kind_shows_no_card() {
    assert_eq!(
        view(vec![("loop.paused", json!({"kind": "mystery"}))]).card,
        None
    );
    assert_eq!(view(vec![("loop.paused", json!({}))]).card, None);
}

#[test]
fn a_limit_card_without_numbers_counts_zero() {
    let v = view(vec![("loop.paused", json!({"kind": "limit"}))]);
    assert_eq!(v.card, Some(Card::Limit { steps: 0, limit: 0 }));
}

#[test]
fn the_end_of_a_turn_clears_the_card_stops_unfinished_steps_and_lists_what_to_resume() {
    let v = view(vec![
        call("a", "one"),
        call("b", "two"),
        call("c", "three"),
        ("tool.started", json!({"id": "b"})),
        (
            "tool.finished",
            json!({"id": "c", "outcome": "done", "text": "ok"}),
        ),
        ("gate.asked", json!({"id": "a"})),
        (
            "turn.ended",
            json!({"reason": "interrupted", "resume": [
            {"name": "one", "state": "not_run"}, {"name": "two", "state": "maybe"}]}),
        ),
    ]);
    assert_eq!(v.card, None);
    assert_eq!(step(&v, "a").state, "stopped");
    assert_eq!(step(&v, "b").state, "stopped");
    assert_eq!(
        step(&v, "c").state,
        "done",
        "a finished step keeps its outcome"
    );
    assert_eq!(
        v.resume,
        vec![
            ResumeTool {
                name: "one".into(),
                state: "not_run".into()
            },
            ResumeTool {
                name: "two".into(),
                state: "maybe".into()
            },
        ]
    );
}

#[test]
fn a_turn_that_ended_normally_has_nothing_to_resume() {
    let v = view(vec![
        call("a", "one"),
        ("turn.ended", json!({"reason": "done"})),
    ]);
    assert!(v.resume.is_empty());
}

#[test]
fn a_user_message_does_not_touch_the_loop_view() {
    let all = vec![stored(1, "chat.user", &json!({"text": "hi"}))];
    let items = project(&all);
    assert!(matches!(&items[0], Item::User { .. }));
}

#[test]
fn a_step_knows_how_much_text_was_said_before_it_in_page_units() {
    let v = view(vec![
        ("text.delta", json!({"text": "先看一下"})),
        call("c1", "shell"),
        ("text.delta", json!({"text": "😀好"})),
        call("c2", "shell"),
    ]);
    assert_eq!(step(&v, "c1").at, Some(4));
    assert_eq!(step(&v, "c2").at, Some(7));
}

#[test]
fn the_latest_check_of_the_goal_is_the_turns_verdict() {
    let v = view(vec![
        (
            "goal.verdict",
            json!({"scope": "goal", "passed": false, "gaps": ["沒有截圖"], "round": 1}),
        ),
        (
            "goal.verdict",
            json!({"scope": "goal", "passed": true, "gaps": [], "round": 2}),
        ),
    ]);
    let got = v.verdict.unwrap();
    assert!(got.passed && got.gaps.is_empty() && got.round == 2 && !got.unclear);
    let v = view(vec![(
        "goal.verdict",
        json!({"scope": "check", "passed": false, "gaps": ["要登入"], "round": 1, "needs_person": true}),
    )]);
    let got = v.verdict.unwrap();
    assert_eq!((got.scope.as_str(), got.needs_person), ("check", true));
    assert_eq!(got.gaps, ["要登入"]);
    assert!(view(Vec::new()).verdict.is_none());
}

#[test]
fn a_call_started_while_written_shows_its_whole_arguments_once_its_step_is_written() {
    let part = json!({"action": "batch", "steps": [{"n": 1}]});
    let whole = json!({"action": "batch", "steps": [{"n": 1}, {"n": 2}]});
    let early = vec![
        (
            "tool.call",
            json!({"id": "a", "name": "t", "args": part, "partial": true}),
        ),
        ("tool.started", json!({"id": "a"})),
    ];
    assert_eq!(step(&view(early.clone()), "a").args, part);
    let mut all = early;
    all.push((
        "step.model",
        json!({"step": 1, "text": "", "calls": [{"id": "a", "name": "t", "args": whole}]}),
    ));
    all.push((
        "tool.finished",
        json!({"id": "a", "outcome": "done", "text": "ok", "duration_ms": 1}),
    ));
    let v = view(all);
    assert_eq!(v.steps.len(), 1);
    assert_eq!(step(&v, "a").args, whole);
}

proptest::proptest! {
    // INV-proj-3
    #[test]
    fn a_turn_read_back_without_its_deltas_splits_at_its_calls_like_the_live_one(
        said in proptest::collection::vec("[a-z查。]{0,6}", 1..6),
        early in proptest::prelude::any::<bool>(),
    ) {
        let (mut live, mut whole) = (Vec::new(), String::new());
        for (i, t) in said.iter().enumerate() {
            if !t.is_empty() {
                let gap = if whole.is_empty() { "" } else { "\n\n" };
                let shown = format!("{gap}{t}");
                whole.push_str(&shown);
                live.push(("text.delta", json!({ "text": shown })));
            }
            if i + 1 == said.len() {
                live.push(("text.done", json!({ "text": whole })));
                break;
            }
            let id = format!("c{i}");
            let model = json!({ "text": t, "calls": [{ "id": id, "name": "shell", "args": {} }] });
            live.push(("step.model", model));
            live.push(call(&id, "shell"));
            if early {
                // begun while the model was still writing it: the call is written down first
                let at = live.len() - 2;
                live.swap(at, at + 1);
            }
        }
        let stored: Vec<_> = live.iter().filter(|e| e.0 != "text.delta").cloned().collect();
        let at = |events| view(events).steps.iter().map(|s| s.at).collect::<Vec<_>>();
        proptest::prop_assert_eq!(at(stored), at(live));
    }
}

#[test]
fn words_a_rule_threw_away_do_not_move_the_answer_into_the_trail() {
    let v = view(vec![
        ("step.model", json!({ "text": "草稿", "calls": [] })),
        call("c1", "shell"),
        ("text.done", json!({ "text": "答案" })),
    ]);
    assert_eq!(step(&v, "c1").at, Some(0));
}
