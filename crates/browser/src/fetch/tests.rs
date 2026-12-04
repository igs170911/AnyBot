//! Tests of web_fetch against small servers on this machine (FR-br-23).

use std::sync::Arc;

use anybot_tools::test_support::{AllowAll, setup};
use anybot_tools::{BoxFuture, Gate, GateCall, Tool, Verdict};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;

/// A status line, headers and a body.
pub(super) type Reply = (String, Vec<(String, String)>, Vec<u8>);

/// Serve `route(path)` on a free port.
pub(super) async fn serve(route: fn(&str, u16, &str) -> Reply) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.ok();
    let Some(listener) = listener else {
        return 0;
    };
    let port = listener.local_addr().map_or(0, |a| a.port());
    tokio::spawn(async move {
        while let Ok((mut s, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).into_owned();
                let path = req.split_whitespace().nth(1).unwrap_or("/").to_owned();
                let (status, headers, body) = route(&path, port, &req);
                let mut out = format!(
                    "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n",
                    body.len()
                );
                for (k, v) in headers {
                    out.push_str(&format!("{k}: {v}\r\n"));
                }
                out.push_str("\r\n");
                let _ = s.write_all(out.as_bytes()).await;
                let _ = s.write_all(&body).await;
                let _ = s.shutdown().await;
            });
        }
    });
    port
}

fn route(path: &str, port: u16, _request: &str) -> Reply {
    let h = |k: &str, v: &str| vec![(k.to_owned(), v.to_owned())];
    match path {
        "/big5" => (
            "200 OK".into(),
            h("Content-Type", "text/html; charset=big5"),
            [b"<p>".as_slice(), &[0xA7, 0x41, 0xA6, 0x6E], b"</p>"].concat(),
        ),
        "/loop" => ("302 Found".into(), h("Location", "/loop"), vec![]),
        "/meta" => (
            "302 Found".into(),
            h("Location", "http://169.254.169.254/latest/"),
            vec![],
        ),
        "/other-host" => (
            "302 Found".into(),
            h("Location", &format!("http://localhost:{port}/big5")),
            vec![],
        ),
        "/huge" => (
            "200 OK".into(),
            h("Content-Type", "text/plain"),
            vec![b'a'; 4 * 1024 * 1024],
        ),
        "/long" => (
            "200 OK".into(),
            h("Content-Type", "text/plain"),
            vec![b'b'; 30_000],
        ),
        "/png" => ("200 OK".into(), h("Content-Type", "image/png"), vec![0; 10]),
        _ => ("404 Not Found".into(), vec![], b"no".to_vec()),
    }
}

pub(super) struct Deny;

impl Gate for Deny {
    fn check<'a>(&'a self, _call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(async { Verdict::Deny("refused for the test".to_owned()) })
    }
}

pub(super) async fn fetch(tool: &WebFetch, url: String) -> anybot_tools::ToolOutput {
    let s = setup("web-fetch", 0).await;
    let (ctx, _stop) = s.ctx("call");
    tool.run(json!({ "url": url }), ctx).await
}

// FR-br-23
#[tokio::test]
async fn a_big5_page_is_read_correctly() {
    let port = serve(route).await;
    let tool = WebFetch::new(Arc::new(AllowAll)).local();
    let out = fetch(&tool, format!("http://127.0.0.1:{port}/big5")).await;
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("你好"), "{}", out.text);
}

// FR-br-23
#[tokio::test]
async fn local_and_internal_addresses_are_never_read() {
    let port = serve(route).await;
    let tool = WebFetch::new(Arc::new(AllowAll));
    for url in [
        format!("http://127.0.0.1:{port}/big5"),
        format!("http://localhost:{port}/big5"),
        "http://10.0.0.5/".to_owned(),
        "http://[::1]/".to_owned(),
        "http://169.254.169.254/latest/".to_owned(),
    ] {
        let out = fetch(&tool, url.clone()).await;
        assert!(out.is_error, "{url}: {}", out.text);
    }
}

// FR-br-23
#[tokio::test]
async fn each_redirect_is_checked_again_and_there_are_at_most_ten() {
    let port = serve(route).await;
    let tool = WebFetch::new(Arc::new(AllowAll)).local();
    let out = fetch(&tool, format!("http://127.0.0.1:{port}/meta")).await;
    assert!(
        out.is_error && out.text.contains("169.254.169.254"),
        "{}",
        out.text
    );
    let out = fetch(&tool, format!("http://127.0.0.1:{port}/loop")).await;
    assert!(out.is_error && out.text.contains("10"), "{}", out.text);
}

// FR-br-23
#[tokio::test]
async fn a_redirect_to_another_site_goes_through_the_gate() {
    let port = serve(route).await;
    let url = format!("http://127.0.0.1:{port}/other-host");
    let allowed = fetch(&WebFetch::new(Arc::new(AllowAll)).local(), url.clone()).await;
    assert!(allowed.text.contains("你好"), "{}", allowed.text);
    let refused = fetch(&WebFetch::new(Arc::new(Deny)).local(), url).await;
    assert!(
        refused.is_error && refused.text.contains("refused"),
        "{}",
        refused.text
    );
}

// FR-br-23
#[tokio::test]
async fn size_and_text_are_cut_and_other_content_is_refused() {
    let port = serve(route).await;
    let tool = WebFetch::new(Arc::new(AllowAll)).local();
    let out = fetch(&tool, format!("http://127.0.0.1:{port}/long")).await;
    assert!(out.text.contains("省略"), "{}", out.text.len());
    assert!(out.text.chars().count() < 20_400);
    let out = fetch(&tool, format!("http://127.0.0.1:{port}/huge")).await;
    assert!(out.text.contains("3 MB"), "{}", out.text.len());
    let out = fetch(&tool, format!("http://127.0.0.1:{port}/png")).await;
    assert!(out.is_error, "{}", out.text);
    let out = fetch(&tool, format!("http://127.0.0.1:{port}/nothing")).await;
    assert!(out.is_error && out.text.contains("404"), "{}", out.text);
}
