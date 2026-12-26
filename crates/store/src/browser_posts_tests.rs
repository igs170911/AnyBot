//! Tests of the post log.

use super::{NewBrowserPost, PostFilter};
use crate::Db;
use crate::Repeat;
use crate::test_support::temp_dir;

fn post(profile: i64, url: &str) -> NewBrowserPost {
    NewBrowserPost {
        profile_id: profile,
        bot_id: 1,
        thread_id: 1,
        site: "example.test".into(),
        post_url: url.into(),
        sent_url: String::new(),
        text: "hello".into(),
    }
}

// FR-br-17
#[tokio::test]
async fn a_profile_is_found_by_id_for_the_same_article_only() {
    let db = Db::open(&temp_dir("posts-find")).unwrap();
    db.record_browser_post(post(1, "a.test/p/1"), 60)
        .await
        .unwrap();
    assert!(
        db.recent_browser_post(1, "a.test/p/1", Repeat::at("a.test/p/1", "bye", 60))
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        db.recent_browser_post(2, "a.test/p/1", Repeat::at("a.test/p/1", "bye", 60))
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        db.recent_browser_post(1, "a.test/p/2", Repeat::at("a.test/p/2", "bye", 60))
            .await
            .unwrap()
            .is_none()
    );
}

// FR-br-17, FR-br-24
#[tokio::test]
async fn posts_older_than_the_keep_days_do_not_count_and_are_dropped() {
    let db = Db::open(&temp_dir("posts-old")).unwrap();
    db.record_browser_post(post(1, "a.test/p/1"), 60)
        .await
        .unwrap();
    db.write(|c| {
        c.execute(
            "UPDATE browser_posts SET created_ms = created_ms - 61 * 86400000",
            [],
        )?;
        Ok(())
    })
    .await
    .unwrap();
    assert!(
        db.recent_browser_post(1, "a.test/p/1", Repeat::at("a.test/p/1", "bye", 60))
            .await
            .unwrap()
            .is_none()
    );
    db.record_browser_post(post(1, "a.test/p/2"), 60)
        .await
        .unwrap();
    let all = db.browser_posts(PostFilter::default()).await.unwrap();
    assert_eq!(all.len(), 1, "the old one was dropped");
}

// INV-br-3
#[tokio::test]
async fn the_same_words_at_a_home_page_count_for_a_few_minutes_only() {
    let db = Db::open(&temp_dir("posts-home")).unwrap();
    db.record_browser_post(post(1, "x.test/home"), 60)
        .await
        .unwrap();
    let find = |words: &'static str| {
        let db = db.clone();
        async move {
            let rule = Repeat::at("x.test/home", words, 60);
            db.recent_browser_post(1, "x.test/home", rule)
                .await
                .unwrap()
        }
    };
    assert!(find("hello").await.is_some());
    assert!(find("bye").await.is_none());
    db.write(|c| {
        c.execute(
            "UPDATE browser_posts SET created_ms = created_ms - 11 * 60000",
            [],
        )?;
        Ok(())
    })
    .await
    .unwrap();
    assert!(find("hello").await.is_none(), "a daily post goes out again");
}

// FR-br-22
#[tokio::test]
async fn the_log_can_be_filtered_by_bot_site_and_date() {
    let db = Db::open(&temp_dir("posts-filter")).unwrap();
    db.record_browser_post(post(1, "a.test/1"), 60)
        .await
        .unwrap();
    let mut other = post(1, "b.test/1");
    other.bot_id = 2;
    other.site = "b.test".into();
    db.record_browser_post(other, 60).await.unwrap();
    let by = |f: PostFilter| {
        let db = db.clone();
        async move { db.browser_posts(f).await.unwrap().len() }
    };
    assert_eq!(by(PostFilter::default()).await, 2);
    assert_eq!(
        by(PostFilter {
            bot_id: Some(2),
            ..Default::default()
        })
        .await,
        1
    );
    assert_eq!(
        by(PostFilter {
            site: Some("b.test".into()),
            ..Default::default()
        })
        .await,
        1
    );
    assert_eq!(
        by(PostFilter {
            from_ms: Some(i64::MAX),
            ..Default::default()
        })
        .await,
        0
    );
}

// #685
#[tokio::test]
async fn a_desktop_post_is_found_for_its_bot_and_article_only() {
    let db = Db::open(&temp_dir("posts-desktop")).unwrap();
    let mut p = post(super::DESKTOP_PROFILE, "a.test/p/1");
    p.bot_id = 7;
    db.record_browser_post(p, 60).await.unwrap();
    let find = |bot, url: &'static str| {
        let db = db.clone();
        async move {
            db.recent_desktop_post(bot, url, Repeat::at(url, "bye", 60))
                .await
                .unwrap()
        }
    };
    assert!(find(7, "a.test/p/1").await.is_some());
    assert!(find(8, "a.test/p/1").await.is_none());
    assert!(find(7, "a.test/p/2").await.is_none());
    // a page known by its title only counts for the same words
    let mut p = post(super::DESKTOP_PROFILE, "title:Threads");
    p.bot_id = 7;
    db.record_browser_post(p, 60).await.unwrap();
    for (words, found) in [("hello", true), ("bye", false)] {
        let rule = Repeat::at("title:Threads", words, 60);
        let got = db.recent_desktop_post(7, "title:Threads", rule).await;
        assert_eq!(got.unwrap().is_some(), found, "{words}");
    }
    // a browser profile's post is not a desktop post
    db.record_browser_post(post(3, "b.test/x"), 60)
        .await
        .unwrap();
    assert!(find(1, "b.test/x").await.is_none());
}
