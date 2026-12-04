//! The identity web_fetch gives: an ordinary desktop Chrome, in the language of the people who use AnyBot.

/// The Chrome version `web_fetch` says it is.
pub const FETCH_CHROME: &str = "140.0.0.0";
/// What `web_fetch` says about the languages it reads.
pub const ACCEPT_LANGUAGE: &str = "zh-TW,zh;q=0.9,en;q=0.8";

/// The `User-Agent` of Chrome `version` on Linux.
pub fn chrome(version: &str) -> String {
    format!(
        "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{version} Safari/537.36"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_identity_is_a_plain_chrome() {
        let ua = chrome(FETCH_CHROME);
        assert!(ua.contains("Chrome/140.0.0.0 Safari/537.36"), "{ua}");
        assert!(!ua.contains("Headless") && !ua.contains("reqwest"), "{ua}");
    }
}
