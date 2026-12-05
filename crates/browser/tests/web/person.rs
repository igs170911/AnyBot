//! 「你親自登入」 (#550) against a real browser: the Bot's profile is opened in the person's own window
//! (here a script standing in for the person, who logs in and closes it), the Bot waits, and when the
//! window closes the Bot's tab is back at its page with the person's login.
//! Covers `pool/person`.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

use anybot_tools::test_support::setup;

use super::common::{Site, browser_of, browser_or_skip, ok, temp_profile};

const WAIT: Duration = Duration::from_secs(12);

/// A stand-in for the person: the browser, headless, on the same profile and with the same switches the
/// person's window gets (minus the page), logs in at `/set-cookie` and closes. The arguments it was
/// started with are written next to it.
fn person(exe: &std::path::Path) -> PathBuf {
    let dir = temp_profile("person-window");
    ok(std::fs::create_dir_all(&dir), "folder");
    let args = dir.join("args");
    let script = dir.join("person.sh");
    let body = format!(
        "#!/bin/sh\necho \"$@\" > '{}'\nfor a in \"$@\"; do case \"$a\" in --*) set -- \"$@\" \"$a\";; esac; shift; done\nexec '{}' --headless=new --dump-dom \"$@\" \"$LOGIN_URL\" > /dev/null 2>&1\n",
        args.display(),
        exe.display()
    );
    ok(std::fs::write(&script, body), "script");
    ok(
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)),
        "chmod",
    );
    script
}

// #550: closed window → the Bot's tab is back, logged in, and the person's window had nothing automated
#[tokio::test]
async fn the_person_logs_in_in_their_own_window_and_the_bot_goes_on_logged_in() {
    let Some(exe) = browser_or_skip("person window") else {
        return;
    };
    let s = setup("person-window", 0).await;
    let site = Site::start().await;
    let script = person(&exe);
    let env = vec![("LOGIN_URL".to_owned(), site.url("set-cookie"))];
    let browser = browser_of(&s, exe).with_person_window(script.clone(), env);
    assert!(browser.can_open_for_person());
    let (ctx, _stop) = s.ctx("call-1");
    let profile = ok(browser.profile_for(&ctx, None).await, "profile");
    let page = ok(browser.new_page(&ctx, &profile).await, "page");
    ok(page.navigate(&site.url("index.html"), WAIT).await, "open");
    assert_eq!(
        ok(page.evaluate("document.cookie").await, "cookie"),
        serde_json::json!("")
    );

    let closed = ok(
        browser.open_for_person(s.thread).await,
        "open for the person",
    );
    // while the window is open the person drives and the Bot's browser of that profile is gone
    assert!(browser.is_taken(s.thread));
    ok(
        tokio::time::timeout(Duration::from_secs(30), closed).await,
        "the window closes",
    )
    .ok();
    assert!(!browser.is_taken(s.thread));
    assert!(!browser.person_window(s.thread));

    let back = ok(browser.page(&ctx, None).await, "the Bot's tab is back");
    let (url, _) = back.url_title().await;
    assert_eq!(url, site.url("index.html"));
    assert_eq!(
        ok(back.evaluate("document.cookie").await, "cookie"),
        serde_json::json!("sid=A1")
    );
    let args = ok(
        std::fs::read_to_string(script.with_file_name("args")),
        "args",
    );
    assert!(args.contains("--password-store=basic"), "{args}");
    assert!(args.contains(&site.url("index.html")), "{args}");
    assert!(!args.contains("remote-debugging"), "{args}");
    browser.end_turn(anybot_browser::Owner::of(&ctx)).await;
}
