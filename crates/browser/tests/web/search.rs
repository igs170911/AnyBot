//! `web_search` through the tool list: Exa when a key is saved, the browser's search page otherwise (spec to add: web_search).

use std::sync::Arc;

use anybot_browser::Browser;
use anybot_store::{FileSource, Kind, NewSecret, Vault};
use anybot_tools::test_support::{AcceptAll, AllowAll, Setup, setup};
use anybot_tools::{PermitCheck, Tool, ToolOutput};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::common::{browser_or_skip, ok};

/// Serve `answer(request)` for every connection; the requests are collected.
async fn serve(answer: fn(&str) -> (u16, String)) -> (String, Arc<std::sync::Mutex<Vec<String>>>) {
    let listener = ok(TcpListener::bind("127.0.0.1:0").await, "bind");
    let base = format!("http://{}", ok(listener.local_addr(), "addr"));
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = seen.clone();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = listener.accept().await {
            let log = log.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 16384];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).into_owned();
                let (code, body) = answer(&req);
                if let Ok(mut l) = log.lock() {
                    l.push(req);
                }
                let out = format!(
                    "HTTP/1.1 {code} X\r\nConnection: close\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                let _ = s.write_all(out.as_bytes()).await;
                let _ = s.shutdown().await;
            });
        }
    });
    (base, seen)
}

fn exa_ok(req: &str) -> (u16, String) {
    if req.to_lowercase().contains("x-api-key: exa-test-key") && req.starts_with("POST /search") {
        let body = json!({ "results": [
            { "title": "Best car seats", "url": "https://seats.example/best", "publishedDate": "2025-06-01T00:00:00.000Z", "text": "Top picks for 2025" }
        ]});
        (200, body.to_string())
    } else {
        (401, "{}".to_owned())
    }
}

fn page(req: &str) -> (u16, String) {
    if req.contains("GET /html/?q=car+seat") || req.contains("GET /html/?q=car%20seat") {
        let link = "//duckduckgo.com/l/?uddg=https%3A%2F%2Fother.example%2Fseat&rut=z";
        (
            200,
            format!(
                "<html><body><div class='result'><a class='result__a' href='{link}'>Seat review</a><a class='result__snippet'>Detailed review</a></div></body></html>"
            ),
        )
    } else {
        (404, "no".to_owned())
    }
}

fn tool(browser: &Browser) -> Arc<dyn Tool> {
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let mut all = browser.tools(&check);
    all.retain(|t| t.name() == "web_search");
    ok(all.pop().ok_or("no web_search"), "web_search is offered")
}

async fn with_key(name: &str, key: Option<&str>) -> (Setup, Browser) {
    let s = setup(name, 0).await;
    let dir = ok(s.db.path().parent().ok_or("no dir"), "folder").to_path_buf();
    let vault = Vault::new(Arc::new(FileSource::new(&dir)));
    if let Some(key) = key {
        let new = NewSecret {
            kind: Kind::CommandKey,
            name: "EXA_API_KEY".into(),
            env_name: Some("EXA_API_KEY".into()),
            hint: String::new(),
            bots: vec![s.bot],
            value: key.into(),
        };
        ok(vault.add_secret(&s.db, new).await, "add the key");
    }
    let b = Browser::new(s.db.clone(), Arc::new(AllowAll)).with_vault(vault);
    (s, b)
}

async fn search(s: &Setup, t: &Arc<dyn Tool>, query: &str) -> ToolOutput {
    let (ctx, _stop) = s.ctx("search");
    t.run(json!({ "query": query }), ctx).await
}

// spec to add: web_search (no FR yet)
#[tokio::test]
async fn with_an_exa_key_the_search_goes_to_exa_and_lists_what_it_found() {
    let (exa, seen) = serve(exa_ok).await;
    let (s, b) = with_key("search-exa", Some("exa-test-key")).await;
    let t = tool(&b.with_search_endpoints(&exa, "http://127.0.0.1:1"));
    let out = search(&s, &t, "car seat").await;
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("Best car seats"), "{}", out.text);
    assert!(
        out.text.contains("https://seats.example/best"),
        "{}",
        out.text
    );
    assert!(out.text.contains("2025-06-01"), "{}", out.text);
    assert!(!out.text.contains("exa-test-key"));
    let first = seen.lock().map(|l| l[0].clone()).unwrap_or_default();
    assert!(first.contains("\"query\":\"car seat\""), "{first}");
}

// spec to add: web_search (no FR yet)
#[tokio::test]
async fn without_a_key_the_search_page_is_read_in_the_bots_browser() {
    let Some(exe) = browser_or_skip("search_page") else {
        return;
    };
    let (base, _seen) = serve(page).await;
    let (s, b) = with_key("search-page", None).await;
    let b = b
        .with_executable(exe)
        .with_search_endpoints("http://127.0.0.1:1", &base);
    let t = tool(&b);
    let out = search(&s, &t, "car seat").await;
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("Seat review"), "{}", out.text);
    assert!(
        out.text.contains("https://other.example/seat"),
        "{}",
        out.text
    );
    assert!(out.text.contains("Detailed review"), "{}", out.text);
    b.shutdown_all().await;
}

// spec to add: web_search (no FR yet)
#[tokio::test]
async fn when_exa_refuses_the_key_the_browser_is_tried_and_the_reason_is_told() {
    let (exa, _) = serve(exa_ok).await;
    let (s, b) = with_key("search-bad-key", Some("wrong")).await;
    let t = tool(&b.with_search_endpoints(&exa, "http://127.0.0.1:1"));
    let out = search(&s, &t, "car seat").await;
    assert!(out.is_error, "no browser here, so it fails: {}", out.text);
    assert!(out.text.contains("Exa 搜尋失敗：HTTP 401"), "{}", out.text);
}

// #671: with no key and no working search page, the model is told where the person sets the key
#[tokio::test]
async fn without_a_key_a_failed_search_points_to_the_web_search_settings() {
    let (s, b) = with_key("search-no-key", None).await;
    let t = tool(&b.with_search_endpoints("http://127.0.0.1:1", "http://127.0.0.1:1"));
    let out = search(&s, &t, "car seat").await;
    assert!(out.is_error, "no browser here, so it fails: {}", out.text);
    assert!(out.text.contains("(#/manage/security)"), "{}", out.text);
    assert!(!out.text.contains("EXA_API_KEY"), "{}", out.text);
}
