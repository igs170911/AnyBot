//! Tests of reading results out of Exa's answer and the search page.

use super::*;

#[test]
fn exa_results_become_hits_with_a_short_date() {
    let v = json!({ "results": [
        { "title": "A", "url": "https://a.example/x", "publishedDate": "2025-03-04T00:00:00.000Z", "text": "hello  world" },
        { "title": "no address" }
    ]});
    let hits = parse_exa(&v);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].date, "2025-03-04");
    assert_eq!(hits[0].title, "A");
}

#[test]
fn a_search_page_link_is_turned_into_the_real_address() {
    assert_eq!(
        real_url("//duckduckgo.com/l/?uddg=https%3A%2F%2Fb.example%2Fp%3Fq%3D1&rut=x").as_deref(),
        Some("https://b.example/p?q=1")
    );
    assert_eq!(
        real_url("https://c.example/").as_deref(),
        Some("https://c.example/")
    );
    assert_eq!(real_url("javascript:alert(1)"), None);
    assert_eq!(real_url("/relative"), None);
}

#[test]
fn results_are_listed_with_title_address_date_and_summary() {
    let hits = vec![Hit {
        title: "T".into(),
        url: "https://a.example/".into(),
        date: "2025-01-02".into(),
        snippet: "one\n two".into(),
    }];
    let text = words::search_result("q", "Exa", &hits);
    assert!(text.contains("1. T\n   https://a.example/"), "{text}");
    assert!(text.contains("日期：2025-01-02"), "{text}");
    assert!(text.contains("one two"), "{text}");
    assert!(words::search_result("q", "Exa", &[]).contains("沒有找到結果"));
}

// #671: the model is told where the person sets the key, as a link the chat opens in place
#[test]
fn without_a_key_the_person_is_sent_to_the_web_search_settings() {
    let ask = words::ask_for_key();
    assert!(
        ask.contains("[管理 › 安全 › 網路搜尋](#/manage/security)"),
        "{ask}"
    );
    assert!(!ask.contains("EXA_API_KEY"), "{ask}");
    assert!(!ask.contains("web_search"), "{ask}");
    assert!(words::search_exa_failed("HTTP 401").contains("#/manage/security"));
    assert!(!words::SEARCH_NONE.contains("EXA_API_KEY"));
}
