//! Tests of one port answering plain and TLS connections, over real loopback sockets.

use anybot_store::Target;
use axum::serve::Listener;
use rustls::pki_types::ServerName;
use serde_json::Value;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::*;
use crate::AppState;
use crate::test_support::{temp_db, vault_of};

async fn tls_on(name: &str) -> (Tls, String) {
    let db = temp_db(name);
    let vault = vault_of(&db);
    let names = ["localhost", "127.0.0.1"].map(String::from).to_vec();
    let state = AppState::new(db.clone(), vault.clone()).with_tls_names(names);
    db.set_setting("server.https", Target::System, Value::Bool(true), "t")
        .await
        .unwrap();
    state.tls().refresh(&db, &vault).await.unwrap();
    let root = super::super::certs::root_pem(&db).await.unwrap().unwrap();
    (state.tls().clone(), root)
}

async fn mux_with(tls: Tls) -> (Mux, std::net::SocketAddr) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    (Mux::new(listener, tls).unwrap(), addr)
}

#[tokio::test]
async fn a_plain_connection_is_passed_on_unencrypted_with_its_peer() {
    let (mut mux, addr) = mux_with(Tls::default()).await;
    assert_eq!(mux.local_addr().unwrap().addr, addr);
    let mut client = TcpStream::connect(addr).await.unwrap();
    client.write_all(b"GET / HTTP/1.1\r\n\r\n").await.unwrap();
    let (mut io, peer) = mux.accept().await;
    assert!(!peer.secure);
    assert_eq!(peer.addr, client.local_addr().unwrap());
    let mut got = [0u8; 3];
    io.read_exact(&mut got).await.unwrap();
    assert_eq!(&got, b"GET", "the peeked byte was not consumed");
    io.write_all(b"ok").await.unwrap();
    io.flush().await.unwrap();
    let mut back = [0u8; 2];
    client.read_exact(&mut back).await.unwrap();
    assert_eq!(&back, b"ok");
}

#[tokio::test]
async fn a_tls_connection_is_decrypted_and_marked_secure() {
    let (tls, root) = tls_on("mux-tls").await;
    let (mut mux, addr) = mux_with(tls).await;
    let connector = tokio_rustls::TlsConnector::from(super::super::tests::client_trusting(&root));
    let client = tokio::spawn(async move {
        let tcp = TcpStream::connect(addr).await.unwrap();
        let name = ServerName::try_from("localhost").unwrap();
        let mut s = connector.connect(name, tcp).await.unwrap();
        s.write_all(b"hello").await.unwrap();
        s.flush().await.unwrap();
        s
    });
    let (mut io, peer) = mux.accept().await;
    assert!(peer.secure);
    let mut got = [0u8; 5];
    io.read_exact(&mut got).await.unwrap();
    assert_eq!(&got, b"hello");
    drop(client.await.unwrap());
}

#[tokio::test]
async fn a_tls_hello_while_https_is_off_is_dropped_and_the_next_visitor_still_gets_through() {
    let (mut mux, addr) = mux_with(Tls::default()).await;
    let mut tls_hello = TcpStream::connect(addr).await.unwrap();
    tls_hello.write_all(&[0x16, 3, 1, 0, 0]).await.unwrap();
    let mut rest = Vec::new();
    // the server closes it: no certificate to answer with (at most a TLS alert, record type 0x15)
    let _ = tls_hello.read_to_end(&mut rest).await;
    assert!(rest.is_empty() || rest[0] == 0x15, "{rest:?}");
    let mut plain = TcpStream::connect(addr).await.unwrap();
    plain.write_all(b"x").await.unwrap();
    let (_, peer) = mux.accept().await;
    assert!(!peer.secure);
}

#[tokio::test]
async fn a_connection_closed_without_a_byte_is_dropped_quietly() {
    let (mut mux, addr) = mux_with(Tls::default()).await;
    drop(TcpStream::connect(addr).await.unwrap());
    let mut next = TcpStream::connect(addr).await.unwrap();
    next.write_all(b"y").await.unwrap();
    let (_, peer) = mux.accept().await;
    assert_eq!(peer.addr, next.local_addr().unwrap());
}
