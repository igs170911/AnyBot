//! The system browsers against a scripted BiDi endpoint (Firefox) and a scripted WebDriver (Safari).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anybot_store::Target;
use anybot_tools::test_support::{AllowAll, setup};
use anybot_tools::{Questions, ToolContext};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;

use crate::act::dispatch;
use crate::pool::Browser;
use crate::provide::coded;

pub(super) type Log = Arc<Mutex<Vec<String>>>;

fn nothing() -> Option<std::path::PathBuf> {
    None
}

/// A 1x1 PNG's header, enough for the size to be read.
fn png_b64() -> String {
    use base64::Engine;
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&1u32.to_be_bytes());
    png.extend_from_slice(&1u32.to_be_bytes());
    png.extend_from_slice(&[8, 2, 0, 0, 0, 0, 0, 0, 0]);
    base64::engine::general_purpose::STANDARD.encode(png)
}

/// What the page says to a script, by what the script is (as JSON text).
fn page_says(expr: &str, at: &Mutex<String>, log: &Log) -> String {
    let here = at.lock().unwrap().clone();
    log.lock().unwrap().push(format!(
        "eval {}",
        expr.chars().take(40).collect::<String>()
    ));
    if expr == "location.href" {
        return here;
    }
    let v = if expr.contains("scrollIntoView") && expr.contains("\"id\":3") {
        json!({ "found": true, "id": 3, "label": "Comment", "tag": "textarea", "editable": true, "disabled": false })
    } else if expr.contains("scrollIntoView") && expr.contains("\"id\":4") {
        json!({ "found": true, "id": 4, "label": "Send", "tag": "button", "editable": false, "disabled": false })
    } else if expr.contains("scrollIntoView") && expr.contains("\"id\":2") {
        json!({ "found": true, "id": 2, "label": "Name", "tag": "input", "editable": true, "disabled": false })
    } else if expr.contains("scrollIntoView") && expr.contains("\"id\":5") {
        json!({ "found": true, "id": 5, "label": "Later", "tag": "button", "editable": false, "disabled": true })
    } else if expr.contains("scrollIntoView") && !expr.contains("\"id\":1") {
        json!({ "found": false })
    } else if expr.contains("scrollIntoView") {
        json!({ "found": true, "id": 1, "label": "More", "tag": "a", "editable": false, "disabled": false })
    } else if expr.contains("\"op\":\"type\"") {
        json!({ "ok": true, "value": "Ann", "secret": false })
    } else if expr.contains("\"op\":\"click\"") {
        log.lock().unwrap().push("click".into());
        json!({ "ok": true })
    } else if expr.contains("\"op\":\"scroll\"") {
        json!({ "y": 400, "max": 900 })
    } else if expr.contains("maxText") {
        json!({
            "url": here, "title": "Example Domain", "text": "Example Domain\nThis domain is for examples.",
            "elements": [
                { "id": 1, "tag": "a", "label": "More", "href": "/more" },
                { "id": 2, "tag": "input", "kind": "text", "label": "Name", "value": "" }
            ],
            "tables": [], "more": 0
        })
    } else if expr.contains("document.title") {
        json!([here, "Example Domain", "Example Domain\nmore text"])
    } else {
        Value::Null
    };
    v.to_string()
}

/// A BiDi endpoint; its address and what it was asked.
pub(super) async fn bidi() -> (String, Log) {
    bidi_on(TcpListener::bind("127.0.0.1:0").await.unwrap())
}

/// The same, on `listener`.
pub(super) fn bidi_on(listener: TcpListener) -> (String, Log) {
    let log: Log = Arc::default();
    let addr = listener.local_addr().unwrap();
    let (l, at) = (
        log.clone(),
        Arc::new(Mutex::new(String::from("about:blank"))),
    );
    tokio::spawn(async move {
        let (sock, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(sock).await.unwrap();
        while let Some(Ok(Message::Text(t))) = ws.next().await {
            let v: Value = serde_json::from_str(t.as_str()).unwrap();
            let p = &v["params"];
            let result = match v["method"].as_str().unwrap() {
                "session.new" => json!({ "sessionId": "S" }),
                "browsingContext.getTree" => json!({ "contexts": [{ "context": "C1" }] }),
                "browsingContext.navigate" => {
                    // a page that takes longer than anybody waits, one that sends on to the machine itself
                    let url = p["url"].as_str().unwrap();
                    if url.contains("slow.example") {
                        tokio::time::sleep(Duration::from_millis(1500)).await;
                    }
                    let to = if url.contains("inward.example") {
                        "http://169.254.169.254/"
                    } else {
                        url
                    };
                    *at.lock().unwrap() = to.to_owned();
                    l.lock()
                        .unwrap()
                        .push(format!("navigate {}", p["url"].as_str().unwrap()));
                    json!({ "navigation": "N" })
                }
                "browsingContext.traverseHistory" => {
                    l.lock().unwrap().push("back".into());
                    json!({})
                }
                "browsingContext.captureScreenshot"
                    if at.lock().unwrap().contains("gone.example") =>
                {
                    return;
                }
                "browsingContext.captureScreenshot" => json!({ "data": png_b64() }),
                // the page answers with an error of its own, or the browser is gone
                "script.evaluate" if at.lock().unwrap().contains("broken.example") => {
                    json!({ "type": "exception", "exceptionDetails": { "text": "TypeError: x" } })
                }
                "script.evaluate" => {
                    let text = page_says(p["expression"].as_str().unwrap(), &at, &l);
                    json!({ "type": "success", "realm": "R", "result": { "type": "string", "value": text } })
                }
                _ => json!({}),
            };
            let reply = json!({ "type": "success", "id": v["id"], "result": result });
            ws.send(Message::text(reply.to_string())).await.unwrap();
        }
    });
    (format!("ws://{addr}/session"), log)
}

/// The request line's path and the body of the next request on `s`.
async fn read_request(s: &mut tokio::net::TcpStream) -> Option<(String, String)> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let n = s.read(&mut chunk).await.unwrap_or(0);
        buf.extend_from_slice(&chunk[..n]);
        let text = String::from_utf8_lossy(&buf).into_owned();
        if let Some((head, rest)) = text.split_once("\r\n\r\n") {
            let want = head
                .lines()
                .find_map(|h| {
                    h.to_lowercase()
                        .strip_prefix("content-length: ")
                        .and_then(|n| n.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            if rest.len() >= want || n == 0 {
                let path = head.lines().next()?.split(' ').nth(1)?.to_owned();
                return Some((path, rest.to_owned()));
            }
        } else if n == 0 {
            return None;
        }
    }
}

/// What the WebDriver answers to `path`.
fn wd_value(
    path: &str,
    args: &Value,
    at: &Mutex<String>,
    log: &Log,
    refused: &Mutex<usize>,
) -> (u16, Value) {
    if path == "/status" {
        return (200, json!({ "ready": true }));
    }
    if path == "/session" {
        let mut left = refused.lock().unwrap();
        if *left > 0 {
            *left -= 1;
            let why = "Could not create a session: You must enable 'Allow remote automation' in the Develop menu";
            return (
                500,
                json!({ "error": "session not created", "message": why }),
            );
        }
        return (200, json!({ "sessionId": "SID", "capabilities": {} }));
    }
    let value = if path.ends_with("/url") {
        let url = args["url"].as_str().unwrap();
        *at.lock().unwrap() = url.to_owned();
        log.lock().unwrap().push(format!("navigate {url}"));
        Value::Null
    } else if path.ends_with("/execute/sync") {
        let script = args["script"].as_str().unwrap();
        let expr = script
            .strip_prefix("return (")
            .and_then(|s| s.strip_suffix(");"))
            .unwrap();
        json!(page_says(expr, at, log))
    } else if path.ends_with("/screenshot") {
        json!(png_b64())
    } else {
        if path.ends_with("/back") {
            log.lock().unwrap().push("back".into());
        }
        Value::Null
    };
    (200, value)
}

/// A WebDriver that refuses the first `refuse` sessions as Safari does while remote automation is off.
pub(super) async fn webdriver(refuse: usize) -> (String, Log) {
    webdriver_on(TcpListener::bind("127.0.0.1:0").await.unwrap(), refuse)
}

/// The same, on `listener`.
pub(super) fn webdriver_on(listener: TcpListener, refuse: usize) -> (String, Log) {
    let log: Log = Arc::default();
    let addr = listener.local_addr().unwrap();
    let (l, at) = (
        log.clone(),
        Arc::new(Mutex::new(String::from("about:blank"))),
    );
    let refused = Arc::new(Mutex::new(refuse));
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = listener.accept().await else {
                return;
            };
            let (l, at, refused) = (l.clone(), at.clone(), refused.clone());
            tokio::spawn(async move {
                let Some((path, body)) = read_request(&mut s).await else {
                    return;
                };
                let args: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                let (status, value) = wd_value(&path, &args, &at, &l, &refused);
                let out = json!({ "value": value }).to_string();
                let head = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    out.len()
                );
                let _ = s.write_all(head.as_bytes()).await;
                let _ = s.write_all(out.as_bytes()).await;
            });
        }
    });
    (format!("http://{addr}"), log)
}

pub(super) struct Rig {
    pub browser: Browser,
    pub ctx: ToolContext,
    thread: i64,
    questions: Questions,
    n: std::cell::Cell<u32>,
    _stop: tokio::sync::watch::Sender<bool>,
}

/// A browser with no Chromium, the system one at `url`, and `source` remembered.
pub(super) async fn rig(name: &str, safari: bool, url: &str, source: &str) -> Rig {
    let s = setup(&format!("sys-{name}"), 0).await;
    let questions = Questions::default();
    let browser = Browser::new(s.db.clone(), Arc::new(AllowAll))
        .with_finder(nothing)
        .with_questions(questions.clone())
        .with_system_endpoint(safari, url);
    s.db.set_setting("browser.source", Target::System, json!(source), "browser")
        .await
        .unwrap();
    let (ctx, stop) = s.ctx("call-1");
    Rig {
        browser,
        ctx,
        thread: s.thread,
        questions,
        n: std::cell::Cell::new(1),
        _stop: stop,
    }
}

impl Rig {
    /// Run one action as the next call of the turn.
    pub async fn act(&self, args: Value) -> anybot_tools::ToolOutput {
        let mut ctx = self.ctx.clone();
        self.n.set(self.n.get() + 1);
        ctx.call_id = format!("call-{}", self.n.get());
        match tokio::time::timeout(
            Duration::from_secs(20),
            dispatch(&self.browser, &args, &ctx),
        )
        .await
        {
            Ok(Ok(out)) => out,
            Ok(Err(e)) => anybot_tools::ToolOutput::error(crate::tool::model_text(&e)),
            Err(_) => anybot_tools::ToolOutput::error("hung".to_owned()),
        }
    }

    fn answer(&self, text: String) -> tokio::task::JoinHandle<()> {
        let (q, thread) = (self.questions.clone(), self.thread);
        tokio::spawn(async move {
            for _ in 0..400 {
                if q.answer(thread, text.clone()) {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
    }
}

pub(super) fn text(o: &anybot_tools::ToolOutput) -> String {
    o.text.clone()
}

/// The output is not an error and says `needle`.
pub(super) fn says(o: &anybot_tools::ToolOutput, needle: &str) {
    assert!(
        !o.is_error && o.text.contains(needle),
        "{needle}: {}",
        o.text
    );
}

async fn walk_the_page(r: &Rig) {
    let none = r.act(json!({ "action": "read" })).await;
    assert!(none.is_error, "{}", text(&none));
    let opened = r
        .act(json!({ "action": "open", "url": "example.com" }))
        .await;
    says(&opened, "Example Domain");
    says(&opened, "https://example.com/");
    let read = r.act(json!({ "action": "read" })).await;
    says(&read, "[1] a「More」");
    says(&read, "[2] input text「Name」");
}

async fn walk_the_steps(r: &Rig) {
    says(&r.act(json!({ "action": "click", "id": 1 })).await, "");
    says(
        &r.act(json!({ "action": "type", "id": 2, "value": "Ann" }))
            .await,
        "Ann",
    );
    says(
        &r.act(json!({ "action": "scroll", "direction": "down" }))
            .await,
        "400",
    );
    says(&r.act(json!({ "action": "back" })).await, "");
    let shot = r.act(json!({ "action": "screenshot" })).await;
    assert!(!shot.is_error && shot.detail.is_some(), "{}", text(&shot));
}

async fn the_whole_walk(safari: bool) {
    let (url, log) = if safari {
        webdriver(0).await
    } else {
        bidi().await
    };
    let r = rig(
        if safari { "walk-s" } else { "walk-f" },
        safari,
        &url,
        "system",
    )
    .await;
    walk_the_page(&r).await;
    walk_the_steps(&r).await;
    let log = log.lock().unwrap().clone();
    for want in ["navigate https://example.com/", "click", "back"] {
        assert!(log.contains(&want.to_owned()), "{want}: {log:?}");
    }
    r.browser.shutdown_all().await;
    assert!(!r.browser.system_open().await);
}

// FR-br-1
#[tokio::test]
async fn firefox_opens_reads_clicks_types_scrolls_goes_back_and_shoots() {
    the_whole_walk(false).await;
}

// FR-br-1
#[tokio::test]
async fn safari_opens_reads_clicks_types_scrolls_goes_back_and_shoots() {
    the_whole_walk(true).await;
}

// FR-br-1
#[tokio::test]
async fn an_action_only_chrome_does_says_so_and_offers_the_download() {
    let (url, _) = bidi().await;
    let r = rig("chrome-only", false, &url, "system").await;
    r.act(json!({ "action": "open", "url": "https://example.com/" }))
        .await;
    // the person is asked; saying not now leaves the words that say what is needed
    let reply = r.answer(coded("browser_get_skip", &json!({})));
    let out = r.act(json!({ "action": "hover", "id": 1 })).await;
    let _ = reply.await;
    assert!(out.is_error);
    assert!(
        text(&out).contains("Chrome 類瀏覽器") && text(&out).contains("hover"),
        "{}",
        text(&out)
    );
    assert!(text(&out).contains("問過"), "{}", text(&out));
    // a send needs the check before posting, which only a Chrome-family browser has
    let sent = r
        .act(json!({ "action": "type", "id": 3, "value": "x", "submit": true }))
        .await;
    assert!(
        sent.is_error && text(&sent).contains("發布"),
        "{}",
        text(&sent)
    );
    let sent = r.act(json!({ "action": "click", "id": 4 })).await;
    assert!(
        sent.is_error && text(&sent).contains("發布"),
        "{}",
        text(&sent)
    );
    // a search box is not a post
    let search = r
        .act(json!({ "action": "type", "id": 2, "value": "x", "submit": true }))
        .await;
    assert!(!search.is_error, "{}", text(&search));
}

// FR-br-1
#[tokio::test]
async fn safari_that_is_not_allowed_yet_gets_a_card_and_is_tried_again() {
    let (url, log) = webdriver(1).await;
    let r = rig("safari-off", true, &url, "system").await;
    let reply = r.answer(coded("browser_safari_retry", &json!({})));
    let out = r
        .act(json!({ "action": "open", "url": "https://example.com/" }))
        .await;
    let _ = reply.await;
    assert!(!out.is_error, "{}", text(&out));
    assert!(
        log.lock()
            .unwrap()
            .iter()
            .any(|l| l.starts_with("navigate"))
    );
}

// FR-br-1
#[tokio::test]
async fn safari_that_stays_off_when_the_person_says_not_now_is_left_alone() {
    let (url, log) = webdriver(5).await;
    let r = rig("safari-skip", true, &url, "system").await;
    let reply = r.answer(coded("browser_get_skip", &json!({})));
    let out = r
        .act(json!({ "action": "open", "url": "https://example.com/" }))
        .await;
    let _ = reply.await;
    assert!(
        out.is_error && text(&out).contains("Safari"),
        "{}",
        text(&out)
    );
    assert!(log.lock().unwrap().is_empty());
    assert!(!r.browser.system_open().await);
}

// FR-set-32
#[test]
fn the_names_and_folders_of_the_system_browsers_are_apart_from_chromium() {
    assert_eq!(super::Kind::Firefox.name(), "Firefox");
    assert_eq!(super::Kind::Safari.name(), "Safari");
}
