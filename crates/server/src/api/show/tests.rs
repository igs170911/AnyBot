//! Tests of showing the Bot a job on the host's screen, from the first press to the ask of its model.

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

use crate::api::screen::tests::{drive, login_with_screen};
use crate::test_support::Client;

async fn chat(c: &mut Client, name: &str) -> i64 {
    let bot = c.post("/api/bots", json!({"name": name})).await;
    let bot = bot.json["id"].as_i64().unwrap();
    let t = c.post(&format!("/api/bots/{bot}/threads"), json!({})).await;
    t.json["id"].as_i64().unwrap()
}

fn press(x: i32, y: i32) -> [Value; 2] {
    ["down", "up"].map(|kind| {
        json!({"type": kind, "x": x, "y": y, "w": 1280, "h": 720, "button": "left", "count": 1, "mods": []})
    })
}

// the Bot never opened a page here: the browser is the person's to show in, or they are told there is none
#[tokio::test]
async fn showing_in_the_browser_without_one_on_this_computer_says_so_and_takes_nothing() {
    let (mut c, state, _fake) = login_with_screen("show_no_browser").await;
    let thread = chat(&mut c, "Browserless").await;
    let url = format!("/api/threads/{thread}/show");
    let _ = state
        .browser()
        .clone()
        .with_executable("/nowhere/chromium".into());
    let r = c.send(Method::PUT, &url, Some(json!({})), &[]).await;
    assert_eq!(
        (r.status, &r.json["code"]),
        (StatusCode::CONFLICT, &json!("show_no_browser"))
    );
    assert!(!state.browser().is_taken(thread) && !state.browser().is_held(thread));
    assert_eq!(c.get(&url).await.json["on"], false);
}

// INV-show-1: a code field's text is in no answer, and a saved secret typed elsewhere is covered
#[tokio::test]
async fn what_is_done_on_the_screen_is_written_down_in_words_without_the_secrets() {
    let (mut c, state, fake) = login_with_screen("show_screen").await;
    let thread = chat(&mut c, "Learner").await;
    let url = format!("/api/threads/{thread}/show");
    assert_eq!(c.get(&url).await.json["on"], false);
    state
        .vault()
        .put(state.db(), "door", "sesame-77")
        .await
        .unwrap();
    fake.show("code");
    let on = c
        .send(Method::PUT, &url, Some(json!({"machine": 1})), &[])
        .await;
    assert_eq!((on.status, &on.json["on"]), (StatusCode::OK, &json!(true)));
    assert!(
        state.screen_hold().is_taken(1),
        "the first press is theirs already"
    );
    let [down, up] = press(100, 190);
    let mut all = vec![down, up, json!({"type": "text", "text": "482913"})];
    all.extend(press(290, 190));
    drive(&state, thread, all).await;
    fake.show("files");
    // the next look at the screen finds the other window
    tokio::time::sleep(std::time::Duration::from_millis(1000)).await;
    let mut all = press(100, 40).to_vec();
    all.extend(
        "sesame-77"
            .chars()
            .map(|ch| json!({"type": "text", "text": ch.to_string()})),
    );
    drive(&state, thread, all).await;
    let got = c.get(&url).await.json;
    let acts: Vec<_> = got["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["act"].as_str().unwrap(), s["name"].as_str().unwrap()))
        .collect();
    assert_eq!(
        acts,
        [
            ("click", "驗證碼"),
            ("type", "驗證碼"),
            ("click", "送出"),
            ("click", "Search"),
            ("type", "Search"),
        ]
    );
    assert_eq!(
        (&got["steps"][1]["text"], &got["steps"][1]["hidden"]),
        (&json!(null), &json!(true))
    );
    let said = got.to_string();
    assert!(
        !said.contains("482913") && !said.contains("sesame-77"),
        "{said}"
    );

    // no model: the reason is told and the steps are still there
    let learn = format!("{url}/learn");
    let none = c.post(&learn, json!({"goal": "x", "keep": []})).await;
    assert_eq!(none.json["code"], "show_empty");
    let lost = c.post(&learn, json!({"goal": "x", "keep": [0, 2]})).await;
    assert_eq!(
        (lost.status, &lost.json["code"]),
        (StatusCode::BAD_GATEWAY, &json!("show_no_model"))
    );
    assert_eq!(c.get(&url).await.json["on"], true);
    let off = c.send(Method::DELETE, &url, None, &[]).await;
    assert_eq!(off.json["on"], false);
    let gone = c.post(&learn, json!({"goal": "x", "keep": [0]})).await;
    assert_eq!(gone.json["code"], "show_gone");
}

#[tokio::test]
async fn nothing_is_written_down_before_it_is_asked_for_nor_in_another_conversation() {
    let (mut c, state, _fake) = login_with_screen("show_other").await;
    let (one, two) = (chat(&mut c, "One").await, chat(&mut c, "Two").await);
    let url = |t: i64| format!("/api/threads/{t}/show");
    c.send(Method::PUT, &url(one), Some(json!({"machine": 1})), &[])
        .await;
    drive(&state, two, press(50, 100).to_vec()).await;
    assert_eq!(c.get(&url(one)).await.json["steps"], json!([]));
    assert_eq!(c.get(&url(two)).await.json["on"], false);
    let missing = c
        .send(Method::PUT, &url(one), Some(json!({"machine": 9})), &[])
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn typing_on_the_screen_does_not_wait_for_a_look_at_every_letter() {
    let (mut c, state, fake) = login_with_screen("show_typing").await;
    let thread = chat(&mut c, "Typist").await;
    let url = format!("/api/threads/{thread}/show");
    fake.show("files");
    c.send(Method::PUT, &url, Some(json!({"machine": 1})), &[])
        .await;
    drive(&state, thread, press(100, 40).to_vec()).await;
    let letters = "a long file name"
        .chars()
        .map(|ch| json!({"type": "text", "text": ch.to_string()}));
    let began = std::time::Instant::now();
    drive(&state, thread, letters.collect()).await;
    // sixteen looks take more than six seconds
    let took = began.elapsed();
    assert!(took < std::time::Duration::from_secs(3), "{took:?}");
    let got = c.get(&url).await.json;
    assert_eq!(got["steps"][1]["text"], "a long file name");
}
