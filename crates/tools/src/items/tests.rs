//! The channel that hands items from the stream to the tool.

use serde_json::json;

use super::*;

#[tokio::test]
async fn items_come_in_the_order_they_were_sent_then_none() {
    let (tx, items) = channel();
    for n in 0..5 {
        assert!(tx.send(json!({ "n": n })));
    }
    drop(tx);
    for n in 0..5 {
        assert_eq!(items.next().await, Some(json!({ "n": n })));
    }
    assert_eq!(items.next().await, None);
}

#[tokio::test]
async fn a_clone_shares_the_same_items() {
    let (tx, items) = channel();
    let other = items.clone();
    tx.send(json!(1));
    tx.send(json!(2));
    drop(tx);
    assert_eq!(items.next().await, Some(json!(1)));
    assert_eq!(other.next().await, Some(json!(2)));
    assert_eq!(other.next().await, None);
}

#[tokio::test]
async fn sending_fails_once_the_items_are_dropped() {
    let (tx, items) = channel();
    drop(items);
    assert!(!tx.send(json!(1)));
}
