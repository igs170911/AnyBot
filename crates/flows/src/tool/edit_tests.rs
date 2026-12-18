//! Tests of the workflow tool's changes to a picture (`edit.rs`) and of an edit call as a whole (`tool.rs`).

use serde_json::json;

use super::changes;
use super::describe::describe;
use super::edit::{Who, add_notes, add_steps};
use super::layout::{COL, ROW, is_tidy, tidy};
use crate::graph::{Graph, Kind, Port};

fn who() -> Who {
    Who {
        me: 1,
        bots: vec![(1, "研究助理".into()), (2, "寫作夥伴".into())],
        providers: vec![(7, "本機".into())],
        my_model: Some((7, "husky".into())),
    }
}

fn made(v: &serde_json::Value) -> Graph {
    let mut g = Graph::new();
    add_steps(&mut g, v, &who(), &mut Vec::new()).unwrap();
    tidy(&mut g);
    g
}

fn at(g: &Graph, id: u64) -> (f64, f64) {
    let n = g.node(id).unwrap();
    (n.x, n.y)
}

fn lines(g: &Graph) -> Vec<(u64, u64)> {
    let mut v: Vec<_> = g.edges.iter().map(|e| (e.from, e.to)).collect();
    v.sort_unstable();
    v
}

// FR-wf-21, FR-wf-23: the steps of a create follow each other in one line from the trigger
#[test]
fn created_steps_follow_each_other_in_one_line() {
    let g = made(&json!({ "steps": [
        { "kind": "bot", "task": "找新聞" },
        { "kind": "check", "condition": "每則都有連結", "bot": "寫作夥伴" },
        { "kind": "approve", "prompt": "要寄出嗎？" },
        { "kind": "output", "notify": true },
    ] }));
    assert_eq!(lines(&g), [(1, 2), (2, 3), (3, 4), (4, 5)]);
    for (i, id) in (1..=5).enumerate() {
        assert_eq!(at(&g, id), (i as f64 * COL, 0.0));
    }
    assert!(matches!(g.node(2).unwrap().kind, Kind::Bot { bot: 1, .. }));
    assert!(matches!(
        &g.node(5).unwrap().kind,
        Kind::Output { bot: None, notify: true, text, .. } if text == "{結果}"
    ));
    assert!(is_tidy(&g));
}

// FR-wf-23: a step put in between pushes what came after one column on
#[test]
fn a_step_in_between_moves_the_rest_along() {
    let mut g = made(&json!({ "steps": [{ "task": "a" }, { "task": "b" }] }));
    let (touched, said) = changes(
        &mut g,
        &json!({ "steps": [{ "kind": "prompt", "text": "主題", "after": 2 }] }),
        &who(),
    )
    .unwrap();
    assert_eq!(touched, [4]);
    assert_eq!(said, ["新增 #4"]);
    assert_eq!(lines(&g), [(1, 2), (2, 4), (4, 3)]);
    assert_eq!(at(&g, 4), (2.0 * COL, 0.0));
    assert_eq!(at(&g, 3), (3.0 * COL, 0.0));
}

#[test]
fn a_branch_goes_beside_and_a_condition_way_is_kept() {
    let mut g =
        made(&json!({ "steps": [{ "kind": "check", "condition": "有連結" }, { "task": "寫" }] }));
    changes(
        &mut g,
        &json!({ "steps": [{ "kind": "output", "notify": true, "after": 2, "port": "no", "branch": true }] }),
        &who(),
    )
    .unwrap();
    let no = g.edges.iter().find(|e| e.to == 4).unwrap();
    assert_eq!((no.from, no.port), (2, Some(Port::No)));
    assert_eq!(lines(&g), [(1, 2), (2, 3), (2, 4)]);
    assert_eq!(at(&g, 3).0, at(&g, 4).0);
    assert!((at(&g, 3).1 - at(&g, 4).1).abs() >= ROW);
}

// FR-wf-23: what the person moved by hand is not laid out again
#[test]
fn a_hand_arranged_picture_keeps_its_places() {
    let mut g = made(&json!({ "steps": [{ "task": "a" }] }));
    g.nodes[1].y = 500.0;
    assert!(!is_tidy(&g));
    changes(&mut g, &json!({ "steps": [{ "task": "b" }] }), &who()).unwrap();
    assert_eq!(at(&g, 2), (COL, 500.0));
    assert_eq!(at(&g, 3), (2.0 * COL, 500.0));
    // unless it is asked to tidy up
    let (_, said) = changes(&mut g, &json!({ "tidy": true }), &who()).unwrap();
    assert_eq!(said, ["重新排整齊"]);
    assert!(is_tidy(&g));
}

#[test]
fn removing_a_step_joins_the_lines_and_the_trigger_stays() {
    let mut g = made(&json!({ "steps": [{ "task": "a" }, { "task": "b" }, { "task": "c" }] }));
    changes(&mut g, &json!({ "remove": [3] }), &who()).unwrap();
    assert_eq!(lines(&g), [(1, 2), (2, 4)]);
    let e = changes(&mut g, &json!({ "remove": [1] }), &who()).unwrap_err();
    assert!(e.contains("觸發不能刪"), "{e}");
    assert!(
        changes(&mut g, &json!({ "remove": [9] }), &who())
            .unwrap_err()
            .contains("#9")
    );
}

// FR-wf-11: the tool's lines keep the same rules as the canvas
#[test]
fn lines_keep_the_rules() {
    let mut g = made(&json!({ "steps": [{ "task": "a" }, { "task": "b" }] }));
    let e = changes(&mut g, &json!({ "connect": [[3, 2]] }), &who()).unwrap_err();
    assert!(e.contains("連不起來"), "{e}");
    assert!(
        changes(&mut g, &json!({ "disconnect": [[1, 3]] }), &who())
            .unwrap_err()
            .contains("沒有線")
    );
    let (_, said) = changes(
        &mut g,
        &json!({ "disconnect": [[2, 3]], "connect": [[1, 3]] }),
        &who(),
    )
    .unwrap();
    assert_eq!(said, ["拿掉 #2→#3 的線", "連起 #1→#3"]);
}

#[test]
fn a_change_only_touches_what_is_given_and_names_must_exist() {
    let mut g = made(&json!({ "steps": [{ "task": "找新聞" }] }));
    let (touched, _) = changes(
        &mut g,
        &json!({ "change": [{ "step": 2, "bot": "寫作夥伴" }] }),
        &who(),
    )
    .unwrap();
    assert_eq!(touched, [2]);
    assert!(matches!(&g.node(2).unwrap().kind, Kind::Bot { bot: 2, task, .. } if task == "找新聞"));
    let e = changes(
        &mut g,
        &json!({ "change": [{ "step": 2, "bot": "沒這個" }] }),
        &who(),
    )
    .unwrap_err();
    assert!(e.contains("沒有叫「沒這個」的 Bot"), "{e}");
    assert!(
        changes(
            &mut g,
            &json!({ "change": [{ "step": 1, "text": "x" }] }),
            &who()
        )
        .is_err()
    );
    let e = changes(&mut g, &json!({ "steps": [{ "kind": "video" }] }), &who()).unwrap_err();
    assert!(e.contains("不認得的步驟種類"), "{e}");
}

#[test]
fn a_model_card_uses_the_askers_model_unless_named() {
    let g = made(&json!({ "steps": [{ "kind": "model", "prompt": "摘要" }] }));
    assert!(
        matches!(&g.node(2).unwrap().kind, Kind::Model { provider_id: 7, model, .. } if model == "husky")
    );
    let mut none = who();
    none.my_model = None;
    let e = add_steps(
        &mut Graph::new(),
        &json!({ "steps": [{ "kind": "model", "prompt": "x" }] }),
        &none,
        &mut Vec::new(),
    );
    assert!(e.unwrap_err().contains("model"));
}

// FR-wf-14: a Bot's sticky note is signed with its name and sits by its card
#[test]
fn sticky_notes_are_signed_and_do_not_overlap() {
    let mut g = made(&json!({ "steps": [{ "task": "a" }] }));
    let mut touched = Vec::new();
    let v = json!({ "notes": [{ "text": "週末改十點？", "near": 2, "color": "green" }, { "text": "第二張", "near": 2 }] });
    assert_eq!(add_notes(&mut g, &v, &who(), &mut touched).unwrap(), 2);
    assert_eq!(touched, [3, 4]);
    let (a, b) = (&g.notes[0], &g.notes[1]);
    assert_eq!((a.author.as_str(), a.color.as_str()), ("研究助理", "green"));
    assert_eq!(b.color, "yellow");
    assert_eq!(a.x, COL);
    assert!(b.y >= a.y + a.h);
    assert!(
        add_notes(
            &mut g,
            &json!({ "notes": [{ "text": "" }] }),
            &who(),
            &mut Vec::new()
        )
        .is_err()
    );
}

#[test]
fn described_with_numbers_ways_and_notes() {
    let mut g =
        made(&json!({ "steps": [{ "kind": "check", "condition": "有連結" }, { "task": "寫" }] }));
    changes(
        &mut g,
        &json!({ "steps": [{ "kind": "output", "notify": true, "after": 2, "port": "no", "branch": true }], "notes": [{ "text": "問一下", "near": 3 }] }),
        &who(),
    )
    .unwrap();
    let text = describe(4, "晨報", &g, &who(), Some("done"));
    assert!(
        text.starts_with("工作流 #4「晨報」\n#1 觸發：手動 → #2"),
        "{text}"
    );
    assert!(
        text.contains("#2 條件（研究助理）：有連結 → 是：#3；否：#4"),
        "{text}"
    );
    assert!(text.contains("便利貼：#5「問一下」（研究助理）"), "{text}");
    assert!(text.ends_with("最近一次執行：完成"), "{text}");
}

#[test]
fn a_webhook_trigger_is_named_in_show_and_list() {
    let mut g = made(&json!({ "steps": [{ "task": "a" }] }));
    if let Kind::Trigger { on, .. } = &mut g.nodes[0].kind {
        *on = crate::graph::On::Webhook;
    }
    assert!(describe(1, "審稿", &g, &who(), None).contains("#1 觸發：Webhook"));
    assert!(super::describe::list_line(1, "審稿", &g, None).ends_with("· Webhook"));
}

#[test]
fn top_level_task_shortcut_creates_a_single_bot_step_when_steps_omitted() {
    let g = made(&json!({ "task": "每晚整理今日待辦並提醒我" }));
    assert_eq!(lines(&g), [(1, 2)]);
    assert!(matches!(
        &g.node(2).unwrap().kind,
        Kind::Bot { bot: 1, task, files: false } if task == "每晚整理今日待辦並提醒我"
    ));
    assert!(g.check().is_ok());
}
