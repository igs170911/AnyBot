//! Tests of every kind of card through the workflow tool: made, changed field by field, refused, and said in words (`edit.rs`, `tool_words.rs`).

use proptest::prelude::*;
use serde_json::{Value, json};

use super::changes;
use super::describe::describe;
use super::edit::Who;
use crate::graph::{Graph, Judge, Kind, Watch};
use crate::schedule::Rule;
use crate::tool_words as w;

fn who() -> Who {
    Who {
        me: 1,
        bots: vec![(1, "研究助理".into()), (2, "寫作夥伴".into())],
        providers: vec![(7, "本機".into()), (8, "雲端".into())],
        my_model: Some((7, "husky".into())),
    }
}

/// One card of every kind after the trigger, numbered 2 to 8.
fn every_kind() -> Graph {
    let mut g = Graph::new();
    let v = json!({ "steps": [
        { "kind": "prompt", "text": "主題" },
        { "kind": "material", "files": ["a", "b"] },
        { "kind": "bot", "task": "找新聞" },
        { "kind": "model", "prompt": "摘要", "provider": "雲端", "model": "big", "system": "短" },
        { "kind": "check", "condition": "有連結" },
        { "kind": "approve", "prompt": "要寄嗎" },
        { "kind": "output" },
    ] });
    changes(&mut g, &v, &who()).unwrap();
    g
}

fn edit(g: &mut Graph, v: &Value) -> Result<Vec<String>, String> {
    changes(g, v, &who()).map(|(_, said)| said)
}

fn kind(g: &Graph, id: u64) -> Value {
    serde_json::to_value(&g.node(id).unwrap().kind).unwrap()
}

// FR-wf-3, FR-wf-23
#[test]
fn every_kind_of_card_changes_only_in_the_fields_given() {
    let mut g = every_kind();
    let before: Vec<Value> = (2..=8).map(|n| kind(&g, n)).collect();
    let said = edit(
        &mut g,
        &json!({ "change": [
            { "step": 2 }, { "step": 3 }, { "step": 4 }, { "step": 5 },
            { "step": 6 }, { "step": 7 }, { "step": 8 },
        ] }),
    )
    .unwrap();
    assert_eq!(said.len(), 7);
    let same: Vec<Value> = (2..=8).map(|n| kind(&g, n)).collect();
    assert_eq!(same, before, "nothing given, nothing changed");

    edit(
        &mut g,
        &json!({ "change": [
            { "step": 2, "text": " 新主題 " },
            { "step": 3, "files": ["c"] },
            { "step": 4, "prompt": "找論文", "hand_files": true },
            { "step": 5, "model": "small", "system": "長", "prompt": "翻譯" },
            { "step": 6, "bot": "寫作夥伴", "condition": "有圖" },
            { "step": 7, "text": "好了嗎" },
            { "step": 8, "bot": "寫作夥伴", "notify": true, "save": true, "text": "寫好了" },
        ] }),
    )
    .unwrap();
    let is = |id: u64, want: &Value| {
        let got = kind(&g, id);
        for (k, v) in want.as_object().unwrap() {
            assert_eq!(&got[k], v, "#{id} {k}");
        }
    };
    is(2, &json!({ "text": "新主題" }));
    is(3, &json!({ "files": ["c"] }));
    is(4, &json!({ "bot": 1, "task": "找論文", "files": true }));
    is(
        5,
        &json!({ "provider_id": 8, "model": "small", "system": "長", "prompt": "翻譯" }),
    );
    is(
        6,
        &json!({ "judge": { "by": "bot", "bot": 2 }, "condition": "有圖" }),
    );
    is(7, &json!({ "prompt": "好了嗎" }));
    is(
        8,
        &json!({ "bot": 2, "notify": true, "save": true, "text": "寫好了" }),
    );
}

#[test]
fn a_call_that_names_what_is_not_there_is_told_so() {
    let refused = |v: &Value, why: &str| {
        let e = edit(&mut every_kind(), v).unwrap_err();
        assert!(e.contains(why), "{e} / {why}");
    };
    refused(&json!({ "change": [{ "step": 99, "text": "x" }] }), "#99");
    refused(&json!({ "connect": [[2, 99]] }), "#99");
    refused(
        &json!({ "steps": [{ "kind": "prompt", "text": "x", "after": 99 }] }),
        "#99",
    );
    refused(&json!({ "notes": [{ "text": "x", "near": 99 }] }), "#99");
    refused(
        &json!({ "steps": [{ "kind": "prompt" }] }),
        "prompt 要有 text",
    );
    refused(&json!({ "steps": [{ "kind": "bot" }] }), "bot 要有 task");
    refused(
        &json!({ "steps": [{ "kind": "model", "prompt": "x", "provider": "沒這家" }] }),
        "沒有叫「沒這家」的模型服務",
    );
}

#[test]
fn a_note_can_be_taken_away_like_a_step() {
    let mut g = every_kind();
    edit(&mut g, &json!({ "notes": [{ "text": "改十點？" }] })).unwrap();
    let id = g.notes[0].id;
    let said = edit(&mut g, &json!({ "remove": [id] })).unwrap();
    assert_eq!(said, [format!("刪掉 #{id}")]);
    assert!(g.notes.is_empty());
}

#[test]
fn show_says_every_kind_of_card_in_words() {
    let mut g = every_kind();
    let text = describe(1, "全部", &g, &who(), Some("failed"));
    for line in [
        "提示詞：主題",
        "素材：2 個檔案",
        "Bot 做事（研究助理）：找新聞",
        "直接問模型（big）：摘要",
        "等你確認：要寄嗎",
        "輸出：放進「研究助理」的聊天",
        "最近一次執行：失敗",
    ] {
        assert!(text.contains(line), "{line} / {text}");
    }
    edit(
        &mut g,
        &json!({ "change": [{ "step": 4, "hand_files": true }, { "step": 8, "notify": true, "save": true }] }),
    )
    .unwrap();
    let text = describe(1, "全部", &g, &who(), None);
    assert!(text.contains("研究助理，要交檔案"), "{text}");
    assert!(
        text.contains("放進「研究助理」的聊天、通知你、存成檔案"),
        "{text}"
    );

    let bot = |b: i64| format!("B{b}");
    let nowhere = Kind::Output {
        bot: None,
        notify: false,
        save: false,
        text: String::new(),
    };
    assert!(w::card(&nowhere, &bot).contains("還沒選放哪裡"));
    let by_model = Kind::Check {
        judge: Judge::Model {
            provider_id: 7,
            model: "husky".into(),
        },
        condition: "有圖".into(),
    };
    assert_eq!(w::card(&by_model, &bot), "條件（husky）：有圖");
}

fn said(rule: &Value) -> String {
    let r: Rule = serde_json::from_value(rule.clone()).unwrap();
    w::rule(&r)
}

// FR-sch-2: each way of repeating is said the way the person would
#[test]
fn a_time_rule_is_said_in_words() {
    for (rule, want) in [
        (
            json!({ "freq": "once", "date": "2027-01-02", "time": "08:00" }),
            "2027-01-02 一次 08:00",
        ),
        (json!({ "freq": "minutes", "every": 15 }), "每 15 分鐘"),
        (json!({ "freq": "hours", "time": "00:30" }), "每小時 00:30"),
        (
            json!({ "freq": "days", "every": 2, "time": "08:00" }),
            "每 2 天 08:00",
        ),
        (
            json!({ "freq": "weeks", "days": ["mo", "tu", "we", "th", "fr", "sa", "su"], "time": "09:00" }),
            "每週一、二、三、四、五、六、日 09:00",
        ),
        (
            json!({ "freq": "months", "day": 5, "time": "09:00" }),
            "每月 5 號 09:00",
        ),
        (
            json!({ "freq": "months", "nth": { "week": 2, "day": "tu" }, "time": "09:00" }),
            "每月第 2 個星期二 09:00",
        ),
        (
            json!({ "freq": "months", "nth": { "week": -1, "day": "fr" }, "time": "09:00" }),
            "每月最後一個星期五 09:00",
        ),
        (
            json!({ "freq": "years", "month": 3, "day": 4, "time": "09:00" }),
            "每年 3 月 4 日 09:00",
        ),
    ] {
        assert_eq!(said(&rule), want, "{rule}");
    }
    let page = Watch {
        url: "https://example.com".into(),
        words: "特價".into(),
    };
    let hourly: Rule =
        serde_json::from_value(json!({ "freq": "minutes", "every": 30, "time": "" })).unwrap();
    assert_eq!(
        w::watching(&page, &hourly),
        "https://example.com裡的「特價」 有變化時（每 30 分鐘看一次）"
    );
}

#[test]
fn how_the_last_run_went_and_where_a_condition_leads() {
    for (state, want) in [
        ("queued", "排隊中"),
        ("running", "執行中"),
        ("waiting", "等你確認"),
        ("stopped", "已停止"),
        ("interrupted", "中斷"),
        ("new-state", "new-state"),
    ] {
        assert_eq!(w::last_run(state), format!("最近一次執行：{want}"));
    }
    let no = ["#3".to_owned()];
    assert_eq!(w::leads(true, &[], &no), "是：（停）；否：#3");
    assert_eq!(w::note(4, "想一下", ""), "#4「想一下」");
    assert!(w::list_line(1, "晨報", 2, "手動", "完成").ends_with("手動 · 完成"));
}

proptest! {
    // INV-flow-2: whatever a call asks for, the picture keeps its rules and its trigger
    #[test]
    fn any_mix_of_edits_leaves_a_picture_that_keeps_the_rules(
        remove in prop::collection::vec(1u64..12, 0..4),
        connect in prop::collection::vec((1u64..12, 1u64..12), 0..6),
        cut in prop::collection::vec((1u64..12, 1u64..12), 0..3),
    ) {
        let mut g = every_kind();
        let calls = remove
            .iter()
            .map(|r| json!({ "remove": [r] }))
            .chain(cut.iter().map(|(a, b)| json!({ "disconnect": [[a, b]] })))
            .chain(connect.iter().map(|(a, b)| json!({ "connect": [[a, b]] })));
        for v in calls {
            let mut next = g.clone();
            if edit(&mut next, &v).is_ok() {
                g = next;
            }
            prop_assert!(g.check().is_ok());
            let has_trigger = matches!(g.node(1).map(|n| &n.kind), Some(Kind::Trigger { .. }));
            prop_assert!(has_trigger);
        }
    }
}
