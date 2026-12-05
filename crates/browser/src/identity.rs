//! What a tab of the headless fallback says about itself: an ordinary Chrome, not "HeadlessChrome",
//! in the `User-Agent` header and in the Client Hints (`sec-ch-ua`). The windowed browser on its
//! own screen (#532) is left exactly as it is; nothing else about the browser is disguised.

use serde_json::{Value, json};

use crate::page::Page;

/// The arguments of `Emulation.setUserAgentOverride` for a browser that reports `user_agent` and `product` (`HeadlessChrome/131.0.6778.33`).
pub fn override_params(user_agent: &str, product: &str) -> Value {
    let full = product.rsplit('/').next().unwrap_or("").to_owned();
    let major = full.split('.').next().unwrap_or("").to_owned();
    let platform = if user_agent.contains("Windows") {
        "Windows"
    } else if user_agent.contains("Macintosh") {
        "macOS"
    } else {
        "Linux"
    };
    let brands = |v: &str| {
        json!([
            { "brand": "Chromium", "version": v },
            { "brand": "Not_A Brand", "version": "24" },
            { "brand": "Google Chrome", "version": v },
        ])
    };
    json!({
        "userAgent": user_agent.replace("HeadlessChrome", "Chrome"),
        "userAgentMetadata": {
            "brands": brands(&major),
            "fullVersionList": [
                { "brand": "Chromium", "version": full },
                { "brand": "Not_A Brand", "version": "24.0.0.0" },
                { "brand": "Google Chrome", "version": full },
            ],
            "fullVersion": full,
            "platform": platform,
            "platformVersion": "",
            "architecture": "x86",
            "model": "",
            "mobile": false,
            "bitness": "64",
        }
    })
}

/// Make `page` of a headless browser say it is an ordinary Chrome. A windowed browser, and one that
/// does not tell its version, are left as they are.
pub async fn apply(page: &Page) {
    let Ok(v) = page.cdp().call("Browser.getVersion", json!({}), None).await else {
        return;
    };
    let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
    if text("userAgent").is_empty() || !text("product").contains("Headless") {
        return;
    }
    let _ = page
        .cmd(
            "Emulation.setUserAgentOverride",
            override_params(text("userAgent"), text("product")),
        )
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome/131.0.6778.33 Safari/537.36";

    #[test]
    fn headless_is_taken_out_of_the_user_agent_and_the_hints() {
        let p = override_params(UA, "HeadlessChrome/131.0.6778.33");
        let ua = p["userAgent"].as_str().unwrap_or_default();
        assert!(ua.contains("Chrome/131.0.6778.33 Safari/537.36"), "{ua}");
        assert!(!p.to_string().contains("Headless"), "{p}");
        let meta = &p["userAgentMetadata"];
        assert_eq!(meta["brands"][2]["version"], "131");
        assert_eq!(meta["fullVersion"], "131.0.6778.33");
        assert_eq!(meta["platform"], "Linux");
    }

    #[test]
    fn the_platform_follows_the_browser() {
        let mac = UA.replace("X11; Linux x86_64", "Macintosh; Intel Mac OS X 10_15_7");
        assert_eq!(
            override_params(&mac, "Chrome/131.0.1")["userAgentMetadata"]["platform"],
            "macOS"
        );
    }
}
