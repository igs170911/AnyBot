//! Tests of following a thread's tab.

use std::sync::Arc;
use std::time::Duration;

use anybot_tools::test_support::{AllowAll, setup};
use tokio::sync::mpsc;

use crate::pool::Browser;

// FR-br-13
#[tokio::test]
async fn a_thread_without_a_tab_is_told_it_is_not_live_and_following_ends_with_the_viewer() {
    let s = setup("follow-idle", 0).await;
    let b = Browser::new(s.db.clone(), Arc::new(AllowAll));
    let (tx, mut rx) = mpsc::channel(4);
    let b2 = b.clone();
    let thread = s.thread;
    let task = tokio::spawn(async move { b2.follow(thread, tx).await });
    let (name, body) = rx.recv().await.expect("a state event");
    assert_eq!(name, "state");
    assert_eq!(body["live"], false);
    drop(rx);
    tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .expect("following stops when nobody watches")
        .expect("no panic");
}
