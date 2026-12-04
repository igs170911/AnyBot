//! The messages of a live view and what a slow page is given.

use serde_json::json;
use tokio::sync::mpsc;

use super::*;

// FR-scr-14
#[test]
fn a_picture_is_a_header_of_four_sizes_and_the_jpeg() {
    let Down::Frame(bytes) = frame(&[0xff, 0xd8, 7], (1280, 720, 2560, 1440)) else {
        unreachable!("a picture");
    };
    assert_eq!(&bytes[..8], &[5, 0, 2, 208, 10, 0, 5, 160]);
    assert_eq!(&bytes[8..], &[0xff, 0xd8, 7]);
}

#[test]
fn a_frame_event_becomes_a_picture_and_the_screen_size_defaults_to_the_page_size() {
    use base64::Engine;
    let data = base64::engine::general_purpose::STANDARD.encode([1u8, 2, 3]);
    let body = json!({"data": data, "w": 800, "h": 600});
    let Some(Down::Frame(bytes)) = down_of("frame", &body) else {
        unreachable!("a picture");
    };
    assert_eq!(&bytes[..8], &[3, 32, 2, 88, 3, 32, 2, 88]);
    assert_eq!(&bytes[8..], &[1, 2, 3]);
    assert_eq!(
        down_of("frame", &json!({"data": "!!", "w": 1, "h": 1})),
        None
    );
    assert_eq!(down_of("nope", &json!({})), None);
    assert_eq!(
        down_of("state", &json!({"live": false})),
        Some(Down::State(json!({"live": false})))
    );
}

#[tokio::test]
async fn a_slow_page_is_given_every_state_and_only_the_newest_picture() {
    let (tx, mut rx) = mpsc::channel(8);
    for d in [
        frame(&[1], (1, 1, 1, 1)),
        Down::State(json!(1)),
        frame(&[2], (1, 1, 1, 1)),
        Down::State(json!(2)),
        frame(&[3], (1, 1, 1, 1)),
    ] {
        tx.send(d).await.unwrap();
    }
    let first = rx.recv().await.unwrap();
    let got = newest(first, &mut rx);
    assert_eq!(got.len(), 3);
    assert_eq!(got[0], Down::State(json!(1)));
    assert_eq!(got[1], Down::State(json!(2)));
    assert_eq!(got[2], frame(&[3], (1, 1, 1, 1)));
}

#[tokio::test]
async fn every_input_is_done_in_order_and_asks_the_pump_to_look() {
    use std::sync::{Arc, Mutex};
    let done = Arc::new(Mutex::new(Vec::new()));
    let poke = Arc::new(Notify::new());
    let seen = done.clone();
    let (tx, task) = take_input(
        move |v| {
            let seen = seen.clone();
            async move { seen.lock().unwrap().push(v["n"].as_i64().unwrap()) }
        },
        poke.clone(),
    );
    tx.send(json!({"n": 1})).await.unwrap();
    tx.send(json!({"n": 2})).await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(5), poke.notified())
        .await
        .expect("a look is asked for");
    drop(tx);
    task.await.unwrap();
    assert_eq!(*done.lock().unwrap(), vec![1, 2]);
}
