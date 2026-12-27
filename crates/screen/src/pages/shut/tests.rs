//! What is closed at the end of a turn, how, and what stays because it cannot be.

use serde_json::json;

use crate::pages::tests::{bots, world};

// INV-screen-11
#[tokio::test]
async fn a_page_with_something_unsaved_stays_and_no_question_is_left_on_the_screen() {
    let w = world("pages-unsaved", &[]).await;
    w.open(1, json!({"file": bots(1)})).await;
    w.fake.unsaved(&bots(1));
    w.end(1).await;
    assert_eq!(w.all(), [bots(1)]);
    assert!(!w.fake.asking());
}

#[tokio::test]
async fn where_the_desktop_closes_windows_nothing_comes_to_the_front() {
    let w = world("pages-direct", &[]).await;
    w.fake.closes_windows();
    w.open(1, json!({"file": bots(1)})).await;
    w.fake.person_opens("mail", true);
    let before = w.fake.acts().len();
    w.end(1).await;
    assert_eq!(w.all(), ["mail"]);
    assert_eq!(w.fake.acts().len(), before);
}
