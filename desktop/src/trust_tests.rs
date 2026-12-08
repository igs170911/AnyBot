//! Unit tests for `trust`.
use super::*;
use crate::test_support::{Fake, scratch};

fn url(s: &str) -> Url {
    Url::parse(s).unwrap()
}

#[test]
fn the_root_comes_from_the_same_host_and_port_over_plain_http() {
    assert_eq!(
        root_url(&url("https://10.0.0.5:7700/")).unwrap().as_str(),
        "http://10.0.0.5:7700/anybot-root.cer"
    );
    // https on its default port: the plain request goes to that same port
    assert_eq!(
        root_url(&url("https://box.example/")).unwrap().as_str(),
        "http://box.example:443/anybot-root.cer"
    );
}

#[test]
fn the_fingerprint_reads_like_the_hosts_card() {
    let fp = fingerprint(b"abc");
    assert_eq!(
        fp,
        "BA:78:16:BF:8F:01:CF:EA:41:41:40:DE:5D:AE:22:23:B0:03:61:A3:96:17:7A:9C:B4:10:FF:61:F2:00:15:AD"
    );
}

#[test]
fn the_root_is_fetched_and_kept_and_an_error_page_is_not_a_root() {
    let der = vec![0x30, 0x0a, 1, 2, 3];
    let body = String::from_utf8_lossy(&der).into_owned();
    let fake = Fake::start(move |p| {
        if p == "/anybot-root.cer" {
            (200, body.clone())
        } else {
            (404, String::new())
        }
    });
    let mut at = fake.url();
    at.set_scheme("https").unwrap();
    let got = fetch_root(&at).unwrap();
    assert_eq!(got, der);
    let dir = scratch("trust");
    assert!(saved_root(&dir).is_none());
    let path = save_root(&dir, &got).unwrap();
    assert_eq!(saved_root(&dir), Some(path.clone()));
    assert_eq!(std::fs::read(path).unwrap(), der);

    let html = Fake::start(|_| (200, "<html>no</html>".to_owned()));
    assert!(fetch_root(&html.url()).is_none());
    assert!(fetch_root(&Fake::closed_port()).is_none());
}

#[test]
fn the_page_trusts_with_one_button_and_shows_the_steps_only_after_a_failure() {
    let at = url("https://10.0.0.5:7700/");
    let file = Path::new("/home/x/AnyBot-root.cer");
    let mac = page(Lang::En, Os::Mac, &at, Some(("AB:CD", file)), None);
    assert!(mac.contains("AB:CD"));
    assert!(mac.contains("action=\"trust\""));
    assert!(mac.contains("name=\"address\" value=\"https://10.0.0.5:7700/\""));
    assert!(mac.contains("connect?address=https%3A%2F%2F10.0.0.5%3A7700%2F"));
    assert!(!mac.contains("open-root"));
    let failed = page(
        Lang::En,
        Os::Mac,
        &at,
        Some(("AB:CD", file)),
        Some("cancelled"),
    );
    assert!(failed.contains("Not trusted: cancelled"));
    assert!(failed.contains("action=\"open-root\""));
    let linux = page(Lang::ZhTw, Os::Linux, &at, Some(("AB:CD", file)), Some("x"));
    assert!(linux.contains("sudo trust anchor --store '/home/x/AnyBot-root.cer'"));
    let none = page(Lang::En, Os::Linux, &at, None, None);
    assert!(none.contains(text(Lang::En, "trust.no_root")));
    assert!(!none.contains("action=\"trust\""));
}

#[test]
fn the_system_command_trusts_the_root_file_and_asks_for_the_password_itself() {
    let file = Path::new("/c/AnyBot-root.cer");
    assert_eq!(
        install_command(Os::Mac, file),
        (
            "security",
            vec![
                "add-trusted-cert".to_owned(),
                "-r".to_owned(),
                "trustRoot".to_owned(),
                "/c/AnyBot-root.cer".to_owned()
            ]
        )
    );
    let (p, args) = install_command(Os::Linux, file);
    assert_eq!(p, "pkexec");
    assert_eq!(args.join(" "), "trust anchor --store /c/AnyBot-root.cer");
}

#[test]
fn form_values_are_percent_encoded() {
    assert_eq!(encode("a b/:?"), "a%20b%2F%3A%3F");
    assert_eq!(encode("x-y.z_~"), "x-y.z_~");
}
