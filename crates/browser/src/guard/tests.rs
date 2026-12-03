//! What the guard refuses outright and how it asks the gate.

use super::*;

// FR-br-11
#[test]
fn cloud_metadata_addresses_are_refused_in_every_spelling() {
    for url in [
        "http://169.254.169.254/latest/meta-data/",
        "http://169.254.0.5/",
        "https://metadata.google.internal/computeMetadata/v1/",
        "http://METADATA.GOOGLE.INTERNAL/",
        "http://[fd00:ec2::254]/latest",
        "http://[::ffff:169.254.169.254]/",
        "http://100.100.100.200/latest/meta-data",
        "http://2852039166/",
        "http://0xA9FEA9FE/",
        "http://[fe80::1]/",
    ] {
        assert!(hard_block(url).is_some(), "{url} must be refused");
    }
}

// FR-br-11
#[test]
fn docker_ports_are_refused_on_any_host() {
    assert!(hard_block("http://example.com:2375/containers/json").is_some());
    assert!(hard_block("http://127.0.0.1:2376/").is_some());
    assert!(hard_block("http://127.0.0.1:2377/").is_none());
}

#[test]
fn only_web_addresses_and_inline_pages_may_be_opened() {
    assert!(hard_block("file:///etc/passwd").is_some());
    assert!(hard_block("chrome://settings").is_some());
    assert!(hard_block("view-source:http://a.b").is_some());
    assert!(hard_block("not a url").is_some());
    assert!(hard_block("about:blank").is_none());
    assert!(hard_block("data:text/html,hi").is_none());
    assert!(hard_block("https://example.com/path?x=1").is_none());
    // addresses the rules decide about, not the guard
    assert!(hard_block("http://127.0.0.1:7700/").is_none());
    assert!(hard_block("http://192.168.1.5/").is_none());
}
