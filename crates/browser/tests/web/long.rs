//! A page longer than one read, read to its end.

use serde_json::json;

use super::common::{Call, Site, browser_or_skip};

/// `from=<n>` in what the model reads.
fn goes_on(text: &str) -> Option<u64> {
    let rest = text.split("from=").nth(1)?;
    let n: String = rest.chars().take_while(char::is_ascii_digit).collect();
    n.parse().ok()
}

// a page longer than one read is read to its end, its table too, and what is in sight always has its numbers
#[tokio::test]
async fn a_very_long_page_is_read_to_its_end() {
    let Some(exe) = browser_or_skip("read_to_end") else {
        return;
    };
    let site = Site::start().await;
    let c = Call::new("read_to_end", exe).await;
    let mut said = c
        .run(json!({"action": "open", "url": site.url("very-long.html")}))
        .await
        .text;
    assert!(said.contains("Buy 0」") && !said.contains("Buy 900」"));
    // the agent hands over so much of a result and drops the rest, the elements first
    assert!(!anybot_tools::clipped(&said) && said.contains("還有"));
    let mut reads = 0;
    while let Some(from) = goes_on(&said) {
        reads += 1;
        assert!(reads < 20, "it never ends");
        said = c.run(json!({"action": "read", "from": from})).await.text;
    }
    assert!(reads > 0 && said.contains("the very end"));
    let mut rows = 0;
    let mut from = Some(0);
    while let Some(at) = from {
        let part = c
            .run(json!({"action": "read", "mode": "table", "from": at}))
            .await
            .text;
        rows += part.matches("Item ").count();
        from = goes_on(&part);
    }
    assert_eq!(rows, 1000);
    let found = c
        .run(json!({"action": "read", "mode": "find", "query": "Buy 990"}))
        .await;
    assert!(found.text.contains("「Buy 990」"), "{}", found.text);
    c.run(json!({"action": "scroll", "direction": "bottom"}))
        .await;
    let down = c.run(json!({"action": "read", "mode": "elements"})).await;
    assert!(down.text.contains("Buy 999」"), "{}", down.text);
    c.end().await;
}
