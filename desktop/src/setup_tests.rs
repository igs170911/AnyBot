use super::*;
use crate::test_support::{Fake, scratch};

const STATE: &str = r#"{"password_set":false,"logged_in":false}"#;

fn page(r: Reply) -> String {
    match r {
        Reply::Page(p) => p,
        Reply::Go(u) => panic!("went to {u}"),
    }
}

#[test]
fn the_form_is_in_the_system_language_and_escapes_what_was_typed() {
    let zh = ask(Lang::ZhTw, "", None);
    assert!(zh.contains("lang=\"zh-TW\""));
    assert!(zh.contains(text(Lang::ZhTw, "setup.title")));
    assert!(zh.contains("action=\"connect\""));
    let en = ask(Lang::En, "\"><script>", Some("<b>"));
    assert!(en.contains("Connect to your AnyBot"));
    assert!(!en.contains("<script>"));
    assert!(en.contains("&lt;b&gt;"));
}

#[test]
fn the_field_is_read_from_the_query() {
    assert_eq!(
        field("x=1&address=10.0.0.5%3A7700", "address").as_deref(),
        Some("10.0.0.5:7700")
    );
    assert_eq!(field("address=a+b", "address").as_deref(), Some("a b"));
    assert_eq!(field("", "address"), None);
}

#[test]
fn an_empty_or_odd_address_is_asked_again() {
    let dir = scratch("setup-odd");
    assert!(page(connect(Lang::En, &dir, "address=")).contains("Enter the host"));
    assert!(page(connect(Lang::En, &dir, "address=ftp%3A%2F%2Fx")).contains("Not an address"));
    assert!(host::load(&dir).is_none());
}

#[test]
fn an_anybot_is_remembered_and_opened_and_found_again_on_start() {
    let dir = scratch("setup-ok");
    let fake = Fake::start(|_| (200, STATE.to_owned()));
    let typed = fake.url().as_str().replace("http://", "");
    let q = format!("address={typed}");
    assert_eq!(connect(Lang::En, &dir, &q), Reply::Go(fake.url()));
    assert_eq!(host::load(&dir), Some(fake.url()));
    assert_eq!(start(Lang::En, &dir), Reply::Go(fake.url()));
}

#[test]
fn a_host_that_is_gone_or_not_anybot_says_so_and_keeps_what_was_typed() {
    let dir = scratch("setup-bad");
    let other = Fake::start(|_| (200, "hi".to_owned()));
    let q = format!("address={}", other.url());
    let p = page(connect(Lang::En, &dir, &q));
    assert!(p.contains("is not an AnyBot"), "{p}");
    assert!(p.contains(&format!("value=\"{}\"", other.url())));
    let gone = Fake::closed_port();
    let p = page(answer(Lang::En, &dir, "x", &gone, Probe::Unreachable));
    assert!(p.contains("Cannot reach"));
    assert!(host::load(&dir).is_none());
    assert!(page(start_with(Lang::En, &dir, Some(&gone), None)).contains("<form"));
    assert!(page(start_with(Lang::En, &dir, Some(&other.url()), None)).contains("<form"));
    assert!(page(start_with(Lang::En, &dir, None, None)).contains("<form"));
}

#[test]
fn with_nothing_remembered_the_anybot_on_this_computer_opens_without_asking() {
    let dir = scratch("setup-here");
    let here = Fake::start(|_| (200, STATE.to_owned()));
    assert_eq!(
        start_with(Lang::En, &dir, Some(&here.url()), None),
        Reply::Go(here.url())
    );
    assert_eq!(host::load(&dir), Some(here.url()));
}

#[test]
fn a_remembered_host_of_this_computer_that_is_not_running_is_started_before_asking() {
    let dir = scratch("setup-here-again");
    let gone = Fake::closed_port();
    host::save(&dir, &gone).unwrap();
    // its program is not there: nothing could be started, so the form says so
    assert!(page(start_with(Lang::En, &dir, Some(&gone), None)).contains("<form"));
    let missing = Path::new("/nonexistent/anybot-host");
    assert!(page(start_with(Lang::En, &dir, Some(&gone), Some(missing))).contains("<form"));
    // another computer that is gone is never started here
    let other = Url::parse("http://10.255.255.1:1/").unwrap();
    assert!(!local::is_here(&other, &gone));
    // the one that answers opens as before
    let here = Fake::start(|_| (200, STATE.to_owned()));
    host::save(&dir, &here.url()).unwrap();
    assert_eq!(
        start_with(Lang::En, &dir, Some(&here.url()), Some(missing)),
        Reply::Go(here.url())
    );
}

#[test]
fn the_go_page_refreshes_to_the_host() {
    let url = Url::parse("http://h:7700/").unwrap();
    assert!(go(&url).contains("content=\"0;url=http://h:7700/\""));
}

#[test]
fn an_untrusted_https_host_shows_how_to_trust_its_root_and_is_not_remembered() {
    let dir = scratch("setup-untrusted");
    let fake = Fake::start(|p| {
        if p == "/anybot-root.cer" {
            (200, "0\n123".to_owned())
        } else {
            (404, String::new())
        }
    });
    let mut at = fake.url();
    at.set_scheme("https").unwrap();
    let p = page(answer(
        Lang::En,
        &dir,
        "x",
        &at,
        Probe::Untrusted(at.clone()),
    ));
    assert!(p.contains(text(Lang::En, "trust.title")), "{p}");
    assert!(p.contains(&crate::trust::fingerprint(b"0\n123")));
    assert!(crate::trust::saved_root(&dir).is_some());
    assert!(host::load(&dir).is_none());
    assert_eq!(
        open_root(&scratch("setup-none")).unwrap_err().kind(),
        std::io::ErrorKind::NotFound
    );
}

#[test]
fn the_form_offers_this_computer_only_when_its_program_is_there() {
    assert!(ask_with(Lang::ZhTw, "", None, true).contains("href=\"local\""));
    assert!(!ask_with(Lang::ZhTw, "", None, false).contains("href=\"local\""));
}

#[test]
fn using_this_computer_opens_its_anybot_or_says_it_did_not_start() {
    let dir = scratch("setup-local");
    let gone = Fake::closed_port();
    let p = page(use_local_with(Lang::En, &dir, Some(&gone), None));
    assert!(p.contains("did not start"), "{p}");
    let here = Fake::start(|_| (200, STATE.to_owned()));
    assert_eq!(
        use_local_with(Lang::En, &dir, Some(&here.url()), None),
        Reply::Go(here.url())
    );
}
