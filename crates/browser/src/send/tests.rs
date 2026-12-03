//! Unit tests for what counts as a send and how an article is named.

use super::{excerpt, is_send_word, post_key, site_of};

// FR-br-16
#[test]
fn only_the_whole_button_text_counts_as_a_send() {
    for yes in ["回覆", "Reply", "  POST ", "送出", "Publish", "submit"] {
        assert!(is_send_word(yes), "{yes}");
    }
    for no in [
        "postal",
        "Post a comment",
        "send message",
        "回覆數",
        "",
        "repost",
    ] {
        assert!(!is_send_word(no), "{no}");
    }
}

// FR-br-17
#[test]
fn one_article_is_one_key_however_the_address_is_written() {
    let a = post_key("https://www.Example.com/p/1/#reply");
    assert_eq!(a, post_key("https://example.com/p/1"));
    assert_ne!(a, post_key("https://example.com/p/2"));
    assert_eq!(site_of("https://Www.Example.com/x"), "www.example.com");
}

#[test]
fn the_words_looked_for_skip_links_and_blank_lines() {
    assert_eq!(
        excerpt("\n  https://a.test/x\nhello there friend"),
        "hello there friend"
    );
    assert_eq!(excerpt("ok"), "ok");
    assert!(
        excerpt("a long line of words that goes past twenty chars")
            .chars()
            .count()
            <= 20
    );
}

// FR-br-17
#[test]
fn tracking_parameters_do_not_make_another_article_but_others_do_and_order_does_not() {
    let a = post_key("https://a.test/v?t=5&utm_source=x&fbclid=1&ref=home");
    assert_eq!(a, post_key("https://a.test/v?t=5"));
    assert_eq!(
        post_key("https://a.test/v?b=2&a=1"),
        post_key("https://a.test/v?a=1&b=2")
    );
    assert_ne!(
        post_key("https://a.test/v?t=5"),
        post_key("https://a.test/v?t=6")
    );
}
