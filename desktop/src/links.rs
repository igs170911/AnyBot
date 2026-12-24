//! A link that opens a new page (`target="_blank"`): the window has no tabs, so another site opens in the person's browser.

use std::process::Command;

use tauri::{Runtime, Url, webview::NewWindowResponse};

/// Whether `url` belongs in the browser: a web page or a mail address that is not on the `host` the
/// window shows (the host's own files need the window's sign-in).
fn is_outside(url: &Url, host: Option<&Url>) -> bool {
    match url.scheme() {
        "http" | "https" => host.is_none_or(|h| h.host_str() != url.host_str()),
        "mailto" => true,
        _ => false,
    }
}

/// The program that opens an address the way the person's system does. The address is one argument, never a shell's text.
const fn opener() -> (&'static str, &'static [&'static str]) {
    if cfg!(target_os = "macos") {
        ("/usr/bin/open", &[])
    } else if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else {
        ("xdg-open", &[])
    }
}

/// Answer the window's page asking for a new window at `url`.
pub fn answer<R: Runtime>(url: &Url, host: Option<&Url>) -> NewWindowResponse<R> {
    if !is_outside(url, host) {
        return NewWindowResponse::Allow;
    }
    let (program, args) = opener();
    if let Err(e) = Command::new(program).args(args).arg(url.as_str()).spawn() {
        eprintln!("anybot-desktop: cannot open the browser: {e}");
    }
    NewWindowResponse::Deny
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_site_opens_in_the_browser_and_the_hosts_own_files_do_not() {
        let url = |s: &str| Url::parse(s).unwrap();
        let host = url("http://localhost:7700/");
        for out in [
            "https://aistudio.google.com/apikey",
            "http://localhost.evil.example/",
            "mailto:a@example.com",
        ] {
            assert!(is_outside(&url(out), Some(&host)), "{out}");
        }
        for stays in [
            "http://localhost:7700/api/files/1",
            "https://localhost:7701/x",
            "about:blank",
            "file:///etc/passwd",
            "javascript:alert(1)",
        ] {
            assert!(!is_outside(&url(stays), Some(&host)), "{stays}");
        }
        assert!(is_outside(&url("https://example.com/"), None));
    }
}
