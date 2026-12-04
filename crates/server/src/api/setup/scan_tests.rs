//! Tests of looking for Ollama on this machine and the local network, on loopback ports only.

use tokio::net::TcpListener;

use super::*;

async fn listening(addr: &str) -> (TcpListener, u16) {
    let l = TcpListener::bind(addr).await.unwrap();
    let port = l.local_addr().unwrap().port();
    (l, port)
}

async fn closed_port() -> u16 {
    let (l, port) = listening("127.0.0.1:0").await;
    drop(l);
    port
}

#[test]
fn the_default_scan_is_ollamas_port_on_this_machine_and_the_lan() {
    let c = ScanConfig::default();
    assert_eq!((c.port, c.lan), (11434, true));
    assert_eq!(OLLAMA_PORT, 11434);
}

#[test]
fn the_neighbours_are_the_254_hosts_of_the_same_24() {
    let all = neighbours(Ipv4Addr::new(192, 168, 7, 99));
    assert_eq!(all.len(), 254);
    assert_eq!(all[0], Ipv4Addr::new(192, 168, 7, 1));
    assert_eq!(all[253], Ipv4Addr::new(192, 168, 7, 254));
    assert!(all.iter().all(|ip| ip.octets()[..3] == [192, 168, 7]));
    assert!(!all.contains(&Ipv4Addr::new(192, 168, 7, 0)));
    assert!(!all.contains(&Ipv4Addr::new(192, 168, 7, 255)));
}

#[tokio::test]
async fn a_sweep_finds_only_the_hosts_with_the_port_open_and_sorts_them() {
    let (_all, port) = listening("0.0.0.0:0").await;
    let targets = ["127.0.0.3", "127.0.0.1", "127.0.0.2"]
        .map(|s| s.parse().unwrap())
        .to_vec();
    let found = sweep(targets, port).await;
    // Linux answers on all of 127.0.0.0/8; macOS only on 127.0.0.1 unless aliases are added
    let want: &[&str] = if cfg!(target_os = "macos") {
        &["127.0.0.1"]
    } else {
        &["127.0.0.1", "127.0.0.2", "127.0.0.3"]
    };
    assert_eq!(
        found,
        want.iter()
            .map(|s| s.parse::<Ipv4Addr>().unwrap())
            .collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn a_sweep_of_a_port_nobody_listens_on_finds_nothing() {
    let port = closed_port().await;
    assert!(sweep(vec![Ipv4Addr::LOCALHOST], port).await.is_empty());
    assert!(sweep(Vec::new(), port).await.is_empty());
}

#[tokio::test]
async fn a_sweep_with_more_targets_than_the_concurrency_limit_still_answers_for_all() {
    let (_l, port) = listening("127.0.0.1:0").await;
    let mut targets = vec![Ipv4Addr::LOCALHOST];
    targets.extend((0..200).map(|i| Ipv4Addr::new(127, 0, 1, i)));
    // only 127.0.0.1 has a listener: the others are refused at once
    assert_eq!(sweep(targets, port).await, [Ipv4Addr::LOCALHOST]);
}

#[tokio::test]
async fn this_machine_is_reported_first_when_it_answers() {
    let (_l, port) = listening("127.0.0.1:0").await;
    let found = scan(ScanConfig { port, lan: false }).await;
    assert_eq!(found, [Ipv4Addr::LOCALHOST]);
}

#[tokio::test]
async fn nothing_listening_means_an_empty_answer_even_for_a_lan_free_scan() {
    let port = closed_port().await;
    assert!(scan(ScanConfig { port, lan: false }).await.is_empty());
}
