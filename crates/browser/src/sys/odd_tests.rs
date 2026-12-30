//! The system browser when things go wrong, and started as a program: a stand-in program that writes down how it was
//! called, with the scripted browser of `tests.rs` listening where it was told to.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anybot_store::Target;
use serde_json::json;
use tokio::net::TcpListener;

use super::tests::{bidi, bidi_on, rig, says, text, webdriver, webdriver_on};
use super::{Driver, bidi::Bidi, classic::Classic};
use crate::error::Error;

/// A program in `dir` that writes its arguments to `dir/args` and stays.
fn stand_in(dir: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let exe = dir.join("browser");
    let args = dir.join("args");
    let script = format!(
        "#!/bin/sh\necho \"$@\" > '{0}.part'\nmv '{0}.part' '{0}'\nexec sleep 1000\n",
        args.display()
    );
    std::fs::write(&exe, script).unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    exe
}

/// How the program was called, and a listener on the port after `flag` in it.
async fn called(dir: &Path, flag: &str) -> (String, TcpListener) {
    for _ in 0..500 {
        if let Ok(args) = std::fs::read_to_string(dir.join("args")) {
            let port = args.split(flag).nth(1).unwrap();
            let port: String = port.chars().take_while(char::is_ascii_digit).collect();
            let at = format!("127.0.0.1:{port}");
            return (args, TcpListener::bind(at).await.unwrap());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the program was not started");
}

// FR-br-1, FR-set-32
#[tokio::test]
async fn firefox_is_started_on_its_own_profile_without_a_window_and_ended() {
    let dir = anybot_store::scratch::dir("browser-tests", "sys-firefox");
    let (exe, profile) = (stand_in(&dir), dir.join("profile"));
    let (at, own) = (dir.clone(), profile.display().to_string());
    let listening = tokio::spawn(async move {
        let (args, listener) = called(&at, "--remote-debugging-port=").await;
        bidi_on(listener);
        args
    });
    let driver = Driver::Bidi(Bidi::start(&exe, &profile).await.unwrap());
    let args = listening.await.unwrap();
    assert!(args.contains("-headless") && args.contains(&own), "{args}");
    assert!(profile.is_dir());
    driver.navigate("https://example.com/").await.unwrap();
    assert_eq!(
        driver.eval("location.href").await.unwrap(),
        "https://example.com/"
    );
    // a program that does not quit when asked is ended
    let quit = tokio::time::timeout(Duration::from_secs(10), driver.shutdown());
    assert!(quit.await.is_ok());
    assert!(Bidi::start(&dir.join("none"), &profile).await.is_err());
}

// FR-br-1
#[tokio::test]
async fn the_driver_of_safari_is_started_on_a_free_port_and_ended() {
    let dir = anybot_store::scratch::dir("browser-tests", "sys-safari");
    let exe = stand_in(&dir);
    let at = dir.clone();
    tokio::spawn(async move {
        let (_, listener) = called(&at, "-p ").await;
        webdriver_on(listener, 0);
    });
    let driver = Driver::Classic(Classic::start(&exe).await.unwrap());
    driver.navigate("https://example.com/").await.unwrap();
    assert!(!driver.screenshot().await.unwrap().is_empty());
    let quit = tokio::time::timeout(Duration::from_secs(5), driver.shutdown());
    assert!(quit.await.is_ok());
}

// FR-br-1: a kind this machine does not have is no browser, whatever is remembered
#[cfg(not(target_os = "macos"))]
#[tokio::test]
async fn safari_is_not_looked_for_away_from_a_mac() {
    let r = rig("no-safari", true, "", "system").await;
    let browser = r.browser.clone().with_system_kind(true);
    let got = browser.system_start(super::Kind::Safari).await;
    assert!(matches!(got, Err(Error::NoBrowser)));
    let (fox, safari) = (
        browser.system_dir(super::Kind::Firefox),
        browser.system_dir(super::Kind::Safari),
    );
    assert!(fox != safari && fox.parent() == safari.parent());
}

// FR-br-5, FR-br-7, FR-br-11
#[tokio::test]
async fn a_step_the_system_browser_cannot_do_says_why() {
    let (url, log) = bidi().await;
    let r = rig("odd-steps", false, &url, "system").await;
    let open = |u: &str| json!({ "action": "open", "url": u });
    says(&r.act(open("https://example.com/")).await, "Example Domain");
    for (args, why) in [
        (json!({ "action": "click", "id": 5 }), "停用"),
        (json!({ "action": "click", "id": 77 }), "[77]"),
        (json!({ "action": "click", "text": "Nowhere" }), "Nowhere"),
        (json!({ "action": "click" }), "id"),
        (
            json!({ "action": "type", "id": 1, "value": "x" }),
            "不是可以輸入文字",
        ),
        (json!({ "action": "type", "id": 2 }), "value"),
        (
            json!({ "action": "type", "id": 2, "secret": 3 }),
            "Chrome 類瀏覽器",
        ),
        (open("http://169.254.169.254/latest"), "169.254"),
        (open("ftp://example.com/"), "網址要是"),
        // a page that sends the browser on to where it may not go
        (open("https://inward.example/"), "169.254"),
    ] {
        let out = r.act(args.clone()).await;
        assert!(
            out.is_error && text(&out).contains(why),
            "{args}: {}",
            text(&out)
        );
    }
    let left = log.lock().unwrap().last().cloned();
    assert_eq!(
        left.as_deref(),
        Some("navigate about:blank"),
        "sent away from it"
    );
    says(&r.act(json!({ "action": "wait", "seconds": 0 })).await, "");
}

// FR-br-4
#[tokio::test]
async fn a_slow_page_is_reported_as_it_is_and_a_browser_that_goes_away_is_started_again() {
    let (url, _) = bidi().await;
    let r = rig("odd-slow", false, &url, "system").await;
    let db = r.browser.db();
    db.set_setting("browser.open_wait_s", Target::System, json!(1), "test")
        .await
        .unwrap();
    let open = |u: &str| json!({ "action": "open", "url": u });
    says(&r.act(open("https://slow.example/")).await, "還沒載入完");
    // scripts of a page can fail: nothing is made up about it
    let read = r.act(open("https://broken.example/")).await;
    assert!(read.is_error, "{}", text(&read));
    says(&r.act(open("https://gone.example/")).await, "");
    let shot = r.act(json!({ "action": "screenshot" })).await;
    assert!(shot.is_error, "{}", text(&shot));
    assert!(
        !r.browser.system_open().await,
        "the next open starts a new one"
    );
}

// FR-br-1: what the driver says went wrong is passed on
#[tokio::test]
async fn a_driver_that_cannot_open_a_session_says_what_it_said() {
    let (root, _) = webdriver(1).await;
    assert!(matches!(
        Classic::open(&root, None).await,
        Err(Error::SafariOff)
    ));
    let driver = Classic::open(&root, None).await.unwrap();
    // the page's script gives no text
    assert!(matches!(
        driver.eval("undefined").await,
        Ok(_) | Err(Error::Cdp(_))
    ));
    assert!(driver.back().await.is_ok());
}
