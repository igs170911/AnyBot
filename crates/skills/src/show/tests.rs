//! Tests of what is written down of a showing, and of the draft made from it.

use std::sync::Mutex;

use anybot_tools::BoxFuture;
use anybot_tools::test_support::setup;
use proptest::prelude::*;

use super::*;

fn spot(role: &str, name: &str, field: Field) -> Spot {
    Spot {
        role: role.into(),
        name: name.into(),
        place: "Shop".into(),
        field,
        ..Spot::default()
    }
}

fn acts(s: &Show) -> Vec<(&str, &str, Option<&str>)> {
    s.steps()
        .iter()
        .map(|s| (s.act.as_str(), s.name.as_str(), s.text.as_deref()))
        .collect()
}

#[test]
fn presses_and_typing_become_steps_in_words() {
    let mut s = Show::default();
    let q = spot("input", "搜尋", Field::Open);
    s.went("open", "https://shop.example");
    s.pressed(&q, false, 1);
    s.typed(&q, "紅");
    s.typed(&q, "茶a");
    s.key(&q, "Backspace", &[]);
    s.key(&q, "ArrowLeft", &[]);
    s.key(&q, "a", &["ctrl".into()]);
    s.key(&q, "Enter", &[]);
    let file = spot("link", "報表", Field::None);
    s.pressed(&file, false, 1);
    s.pressed(&file, false, 2);
    s.pressed(&file, true, 1);
    s.pressed(&file, false, 1);
    s.dragged(&spot("div", "資料夾", Field::None));
    assert_eq!(
        acts(&s),
        [
            ("open", "https://shop.example", None),
            ("click", "搜尋", None),
            ("type", "搜尋", Some("紅茶")),
            ("key", "Enter", None),
            ("double_click", "報表", None),
            ("right_click", "報表", None),
            ("drag", "報表", None),
        ]
    );
    assert_eq!(s.steps()[6].to, "資料夾");
}

#[test]
fn what_the_field_holds_wins_over_the_keys_and_another_field_is_another_step() {
    let mut s = Show::default();
    let mut a = spot("input", "城市", Field::Open);
    s.typed(&a, "tai");
    a.value = Some("Taipei".into());
    s.holds(&a);
    // sent away and emptied: what was typed stays
    a.value = Some(String::new());
    s.holds(&a);
    s.typed(&spot("input", "街道", Field::Open), "x");
    assert_eq!(
        acts(&s),
        [
            ("type", "城市", Some("Taipei")),
            ("type", "街道", Some("x"))
        ]
    );
}

#[test]
fn a_showing_too_long_stops_and_says_so() {
    let mut s = Show::default();
    let b = spot("button", "下一個", Field::None);
    for _ in 0..=MAX_STEPS {
        s.pressed(&b, false, 1);
    }
    assert!(s.full());
    let q = spot("input", "q", Field::Open);
    s.typed(&q, "more");
    s.typed(&q, "more");
    assert_eq!(s.steps().len(), MAX_STEPS);
    assert!(s.steps().iter().all(|s| s.act == "click"));
}

fn secret() -> impl Strategy<Value = Spot> {
    prop_oneof![
        Just(spot("input", "x", Field::Secret)),
        Just(spot("input", "x", Field::Unknown)),
        Just(spot("", "", Field::None)),
        Just(spot("input", "信用卡卡號", Field::Open)),
        Just(spot("input", "Your PIN", Field::Open)),
        Just(Spot {
            hint: "user_password".into(),
            ..spot("input", "x", Field::Open)
        }),
    ]
}

proptest! {
    // INV-show-1: whatever the order, what goes into a secret or unknown field is in no step
    #[test]
    fn what_goes_into_a_secret_field_is_never_written_down(
        ops in prop::collection::vec((secret(), 0u8..5, "[0-9]"), 1..40)
    ) {
        let mut s = Show::default();
        let plain = spot("input", "name", Field::Open);
        for (mut at, what, digit) in ops {
            match what {
                0 => s.typed(&at, &digit),
                1 => s.key(&at, &digit, &[]),
                2 => { at.value = Some(digit); s.holds(&at); }
                3 => s.key(&at, "Backspace", &[]),
                _ => s.typed(&plain, "z"),
            }
        }
        for step in s.steps() {
            let all = format!("{} {} {}", step.name, step.text.clone().unwrap_or_default(), words::show_step(step));
            prop_assert!(!all.chars().any(|c| c.is_ascii_digit()), "{all}");
        }
    }
}

/// A model with one answer.
struct Model(std::result::Result<String, String>, Mutex<String>);

impl ModelAsk for Model {
    fn ask(
        &self,
        _: i64,
        _: &str,
        user: &str,
    ) -> BoxFuture<'_, std::result::Result<String, String>> {
        user.clone_into(&mut self.1.lock().unwrap());
        let a = self.0.clone();
        Box::pin(async move { a })
    }
}

#[tokio::test]
async fn a_showing_becomes_a_draft_that_waits_for_the_person() {
    let s = setup("show-draft", 0).await;
    let mut show = Show::default();
    show.pressed(&spot("button", "匯出", Field::None), false, 1);
    show.typed(&spot("input", "密碼", Field::Secret), "hunter2");
    let answer = json!({"name": "shop 匯出", "description": "shop.example：匯出時用", "instructions": "## 步驟\n1. 點「匯出」"});
    let m = Model(Ok(format!("```json\n{answer}\n```")), Mutex::default());
    let id = draft(&s.db, &m, s.bot, "匯出訂單", show.steps())
        .await
        .unwrap()
        .unwrap();
    let card = pending::card(&s.db, id).await.unwrap().unwrap();
    assert_eq!(card.pending.name, "shop 匯出");
    assert!(s.db.skills_list(false).await.unwrap().is_empty());
    let asked = m.1.lock().unwrap().clone();
    assert!(
        asked.contains("匯出訂單") && asked.contains("1. 點「匯出」（button）"),
        "{asked}"
    );
    assert!(
        asked.contains("內容沒有記下") && !asked.contains("hunter2"),
        "{asked}"
    );
}

#[tokio::test]
async fn no_model_or_no_skill_in_the_answer_says_which() {
    let s = setup("show-nothing", 0).await;
    let down = Model(Err("quota".into()), Mutex::default());
    let got = draft(&s.db, &down, s.bot, "x", &[]).await.unwrap();
    assert_eq!(got, Err(Nothing::NoModel("quota".into())));
    let chatty = Model(Ok("好的！".into()), Mutex::default());
    let got = draft(&s.db, &chatty, s.bot, "x", &[]).await.unwrap();
    assert_eq!(got, Err(Nothing::NoDraft));
}

// the new version is made of the old one only when the model is given it, whoever made it
#[tokio::test]
async fn the_skill_of_the_same_site_or_program_is_given_whole_to_be_merged() {
    let s = setup("show-near", 0).await;
    let skills = [
        ("shop 匯出", "shop.example：匯出時用", "先按舊的「下載」"),
        ("別的網站", "other.example：註冊時用", "不相干"),
        ("加總", "Gnumeric：加總一欄時用", "用 SUM"),
        ("匯出訂單", "每週一用", "同名的"),
    ];
    for (name, about, text) in skills {
        let files = vec![Incoming::new("SKILL.md", save::skill_md(name, about, text))];
        let id = pending::stage(&s.db, "bot", "1", None, files)
            .await
            .unwrap();
        pending::install(&s.db, id).await.unwrap().unwrap();
    }
    let at = |place: &str| Step {
        act: "click".into(),
        name: "匯出".into(),
        place: place.into(),
        ..Step::default()
    };
    let steps = [
        at("訂單 www.shop.example/orders"),
        at("gnumeric a.gnumeric"),
    ];
    let m = Model(Err("quota".into()), Mutex::default());
    let _ = draft(&s.db, &m, s.bot, "匯出訂單", &steps).await.unwrap();
    let asked = m.1.lock().unwrap().clone();
    for (_, _, text) in skills {
        assert_eq!(asked.contains(text), text != "不相干", "{text}: {asked}");
    }
}

#[test]
fn both_ways_a_skill_is_written_follow_the_same_rules() {
    for rule in ["把舊的做法和這次的合併成新的一版", "照記憶裡〔筆記標題〕"]
    {
        assert!(words::SHOW_SYSTEM.contains(rule) && words::LEARN_SYSTEM.contains(rule));
    }
}
