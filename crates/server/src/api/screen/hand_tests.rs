//! The screen of a hand on a page of the host: its state and its video (FR-scr-14, FR-scr-24).

use anybot_machine::{ScreenState, video_error_frame, video_frame};
use futures_util::SinkExt;
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

use super::tests::login_with_screen;
use crate::test_support::hand::{FakeHand, caps, json_of, page, paired, until};

fn unit(m: &Message) -> Option<Vec<u8>> {
    match m {
        Message::Binary(b) => Some(b.to_vec()),
        _ => None,
    }
}

// FR-scr-14, FR-scr-24
#[tokio::test]
async fn the_video_of_a_hand_starts_over_for_each_viewer_and_says_why_it_stopped() {
    let (c, state, _) = login_with_screen("hand-video").await;
    let id = paired(&state, &caps()).await;
    let mut hand = FakeHand::connect(&state, id, caps()).await;
    let path = format!("/api/machines/{id}/screen/video");
    let mut first = page(&c, &path).await;
    hand.watched(true, None).await;
    hand.0
        .media_tx
        .send(video_frame(true, b"one"))
        .await
        .unwrap();
    assert_eq!(until(&mut first, unit).await, b"\x01one");
    first.send(Message::text("")).await.unwrap();
    hand.0
        .media_tx
        .send(video_frame(false, b"two"))
        .await
        .unwrap();
    assert_eq!(until(&mut first, unit).await, b"\0two");

    // the next one needs a picture to start from: the hand begins again, for both
    let mut second = page(&c, &path).await;
    hand.watched(true, None).await;
    hand.0
        .media_tx
        .send(video_frame(true, b"new"))
        .await
        .unwrap();
    assert_eq!(until(&mut second, unit).await, b"\x01new");
    // it says it took it: a page that says nothing is taken for a slow one, and sent less
    second.send(Message::text("")).await.unwrap();
    assert_eq!(state.video().streams.viewers(id), 2);

    // why there is no picture is kept until one comes
    let mut live = page(&c, &format!("/api/machines/{id}/screen/live")).await;
    let error = |v: &Value| v["stream_error"].as_str().map(str::to_owned);
    hand.0
        .media_tx
        .send(video_error_frame("screen_asleep"))
        .await
        .unwrap();
    let why = until(&mut live, |m| json_of(m).as_ref().and_then(error));
    assert_eq!(why.await, "screen_asleep");
    hand.0
        .media_tx
        .send(video_frame(true, b"up"))
        .await
        .unwrap();
    until(&mut live, |m| {
        json_of(m).filter(|v| v["stream_error"].is_null())
    })
    .await;

    until(&mut second, unit).await;
    second.send(Message::text("")).await.unwrap();

    // the line drops: whoever still looks is connected again with the hand (INV-live-2)
    drop(hand);
    let mut hand = FakeHand::connect(&state, id, caps()).await;
    hand.watched(true, None).await;
    hand.0
        .media_tx
        .send(video_frame(true, b"again"))
        .await
        .unwrap();
    assert_eq!(
        until(&mut second, |m| unit(m).filter(|b| b.ends_with(b"again"))).await[0],
        1
    );
    first.close(None).await.unwrap();
    second.close(None).await.unwrap();
    hand.watched(false, None).await;
}

// FR-scr-24, FR-scr-15
#[tokio::test]
async fn a_hand_says_what_its_screen_lacks_and_who_works_on_it() {
    let (c, state, _) = login_with_screen("hand-state").await;
    let mut caps = caps();
    caps.screen_state = Some(ScreenState {
        ready: false,
        code: "permission".into(),
        params: json!({ "app": "AnyBot" }),
    });
    let id = paired(&state, &caps).await;
    let _hand = FakeHand::connect(&state, id, caps).await;
    let bot = anybot_tools::test_support::setup("hand-state-bot", 0).await;
    let mut live = page(&c, &format!("/api/machines/{id}/screen/live")).await;
    let seen = until(&mut live, json_of).await;
    assert_eq!(
        (
            &seen["online"],
            &seen["screen"],
            &seen["ready"],
            &seen["code"]
        ),
        (
            &json!(true),
            &json!(true),
            &json!(false),
            &json!("permission")
        )
    );
    assert_eq!(seen["params"]["app"], "AnyBot");
    assert_eq!(seen["holder"], Value::Null);
    drop(bot);
    // the machine is removed while somebody looks
    state.db().remove_machine(id).await.unwrap();
    until(&mut live, |m| json_of(m).filter(|v| v["screen"] == false)).await;
}

// FR-scr-14, FR-scr-15: the other end of the same line, as `anybot join` runs it
#[tokio::test]
async fn a_hand_sends_its_own_screen_and_takes_the_persons_hands() {
    use anybot_machine::{LiveScreen, parse_video};
    let (_, state, fake) = login_with_screen("hand-own").await;
    let screen = crate::screen_here::HandScreen {
        screen: state.screen().backend().clone(),
        encoders: state.video().encoders.clone(),
        person: anybot_screen::Person::default(),
    };
    let (tx, mut rx) = tokio::sync::mpsc::channel(4);
    let first = tokio::select! {
        () = screen.video(tx) => None,
        f = rx.recv() => f,
    };
    assert!(first.is_some_and(|f| parse_video(&f).is_some_and(|(key, _)| key)));
    let press = json!({"type": "down", "x": 80, "y": 220, "w": 1280, "h": 720, "button": "left", "count": 1, "mods": []});
    assert_eq!(screen.input(press).await, Ok(()));
    assert_eq!(fake.acts().len(), 1);
}
