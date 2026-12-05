//! The host's address: what the person typed made into an origin, and where it is remembered.

use std::path::Path;

use serde::{Deserialize, Serialize};
use tauri::Url;

/// AnyBot's port when the person types neither a scheme nor a port.
pub const DEFAULT_PORT: u16 = 7700;

const FILE: &str = "host.json";

#[derive(Debug, Serialize, Deserialize)]
struct Saved {
    address: String,
}

/// `10.0.0.5`, `10.0.0.5:7700`, `http://h:7700/x`, `https://anybot.example` as an
/// origin (scheme, host, port; no path). A bare host gets `http://` and port 7700.
pub fn normalize(input: &str) -> Option<Url> {
    let input = input.trim();
    if input.is_empty() || input.chars().any(char::is_whitespace) {
        return None;
    }
    let bare = !input.contains("://");
    let mut url = Url::parse(&if bare {
        format!("http://{input}")
    } else {
        input.to_owned()
    })
    .ok()?;
    if bare && url.port().is_none() {
        url.set_port(Some(DEFAULT_PORT)).ok()?;
    }
    origin(&url)
}

/// Only the scheme, host and port of `url`, for http and https.
pub fn origin(url: &Url) -> Option<Url> {
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return None;
    }
    Url::parse(&url.origin().ascii_serialization()).ok()
}

/// The remembered host, if one was saved in `dir` and still reads as an address.
pub fn load(dir: &Path) -> Option<Url> {
    let raw = std::fs::read_to_string(dir.join(FILE)).ok()?;
    let saved: Saved = serde_json::from_str(&raw).ok()?;
    normalize(&saved.address)
}

/// Remember `url` in `dir` (made if missing).
pub fn save(dir: &Path, url: &Url) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let body = serde_json::to_string(&Saved {
        address: url.as_str().to_owned(),
    })?;
    std::fs::write(dir.join(FILE), body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn norm(s: &str) -> Option<String> {
        normalize(s).map(|u| u.to_string())
    }

    #[test]
    fn a_bare_host_gets_http_and_the_anybot_port() {
        assert_eq!(norm("10.0.0.5").as_deref(), Some("http://10.0.0.5:7700/"));
        assert_eq!(
            norm(" 10.0.0.5:8000 ").as_deref(),
            Some("http://10.0.0.5:8000/")
        );
        assert_eq!(norm("box.local").as_deref(), Some("http://box.local:7700/"));
    }

    #[test]
    fn a_full_address_keeps_its_scheme_and_port_and_drops_the_path() {
        assert_eq!(
            norm("https://anybot.example/chat#/x").as_deref(),
            Some("https://anybot.example/")
        );
        assert_eq!(norm("http://h:7701/a?b").as_deref(), Some("http://h:7701/"));
        assert_eq!(norm("HTTPS://H:7700").as_deref(), Some("https://h:7700/"));
    }

    #[test]
    fn what_is_not_a_web_address_is_refused() {
        for bad in ["", "  ", "ftp://h", "file:///etc", "a b", "http://"] {
            assert_eq!(norm(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_host_is_remembered_and_a_broken_file_is_ignored() {
        let dir = crate::test_support::scratch("host");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(load(&dir).is_none());
        let url = normalize("https://h:7700").unwrap();
        save(&dir, &url).unwrap();
        assert_eq!(load(&dir), Some(url));
        std::fs::write(dir.join(FILE), "not json").unwrap();
        assert!(load(&dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
