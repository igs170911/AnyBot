//! Tests of how web_fetch presents itself and of the way back through the
//! Bot's browser when a site refuses a program or a page is empty until its
//! scripts run.

use std::sync::Arc;

use anybot_tools::test_support::{AllowAll, setup};
use anybot_tools::{Tool, ToolOutput};
use serde_json::json;

use super::tests::{Reply, serve};
use super::*;

const GZIPPED: &[u8] = &[
    31, 139, 8, 0, 0, 0, 0, 0, 2, 255, 179, 41, 176, 75, 175, 202, 44, 80, 72, 202, 79, 169, 84,
    72, 44, 42, 202, 44, 75, 77, 177, 209, 47, 176, 3, 0, 10, 45, 13, 3, 24, 0, 0, 0,
];

fn header(request: &str, name: &str) -> String {
    request
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.eq_ignore_ascii_case(name).then(|| v.trim().to_owned())
        })
        .unwrap_or_default()
}

fn html(body: &str) -> Reply {
    (
        "200 OK".into(),
        vec![("Content-Type".into(), "text/html; charset=utf-8".into())],
        body.as_bytes().to_vec(),
    )
}

fn route(path: &str, port: u16, req: &str) -> Reply {
    match path {
        "/headers" => html(&format!(
            "<p>ua={} lang={} accept={} encoding={}</p>",
            header(req, "user-agent"),
            header(req, "accept-language"),
            header(req, "accept").contains("text/html"),
            header(req, "accept-encoding").contains("gzip"),
        )),
        "/gzip" => (
            "200 OK".into(),
            vec![
                ("Content-Type".into(), "text/html".into()),
                ("Content-Encoding".into(), "gzip".into()),
            ],
            GZIPPED.to_vec(),
        ),
        "/set-cookie" => (
            "200 OK".into(),
            vec![
                ("Content-Type".into(), "text/html".into()),
                ("Set-Cookie".into(), "sid=A1; Path=/".into()),
            ],
            b"<p>cookie given, and a few more words so the page is not thin at all. \
               Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor \
               incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam quis.</p>"
                .to_vec(),
        ),
        "/cookie" => html(&format!(
            "<p>cookie={} and enough other words that the page is not thin at all. \
             Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor \
             incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam quis.</p>",
            header(req, "cookie")
        )),
        // refuses what is not a browser: a browser sends Sec-Fetch-Mode
        "/wall" if header(req, "sec-fetch-mode").is_empty() => {
            ("403 Forbidden".into(), vec![], b"go away".to_vec())
        }
        "/wall" => html("<p>the real page behind the wall</p>"),
        "/js" => html(
            "<html><head><title>JS</title></head><body><div id=a></div>\
             <script>document.getElementById('a').textContent='rendered by script'</script></body></html>",
        ),
        "/leaves" => html(&format!(
            "<div></div><script>location.href='http://localhost:{port}/wall'</script>"
        )),
        "/gone" => ("403 Forbidden".into(), vec![], b"no".to_vec()),
        _ => ("404 Not Found".into(), vec![], b"no".to_vec()),
    }
}

async fn run(tool: &WebFetch, bot: i64, url: String) -> ToolOutput {
    let s = setup("fetch-browser", 0).await;
    let (mut ctx, _stop) = s.ctx("call");
    ctx.bot_id = bot;
    tool.run(json!({ "url": url }), ctx).await
}

async fn with_browser() -> Option<(WebFetch, Browser)> {
    let exe = crate::find_browser()?;
    let s = setup("fetch-browser-pool", 0).await;
    let browser = Browser::new(s.db, Arc::new(AllowAll)).with_executable(exe);
    Some((
        WebFetch::new(Arc::new(AllowAll))
            .local()
            .with_browser(browser.clone()),
        browser,
    ))
}

// FR-br-23
#[tokio::test]
async fn the_request_looks_like_a_browsers() {
    let port = serve(route).await;
    let tool = WebFetch::new(Arc::new(AllowAll)).local();
    let out = run(&tool, 1, format!("http://127.0.0.1:{port}/headers")).await;
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("Chrome/140.0.0.0"), "{}", out.text);
    assert!(!out.text.contains("reqwest"), "{}", out.text);
    assert!(out.text.contains("lang=zh-TW"), "{}", out.text);
    assert!(out.text.contains("accept=true"), "{}", out.text);
    assert!(out.text.contains("encoding=true"), "{}", out.text);
}

// FR-br-23
#[tokio::test]
async fn a_compressed_page_is_unpacked() {
    let port = serve(route).await;
    let tool = WebFetch::new(Arc::new(AllowAll)).local();
    let out = run(&tool, 1, format!("http://127.0.0.1:{port}/gzip")).await;
    assert!(out.text.contains("gzip body arrived"), "{}", out.text);
}

// FR-br-23
#[tokio::test]
async fn each_bot_has_its_own_cookies() {
    let port = serve(route).await;
    let tool = WebFetch::new(Arc::new(AllowAll)).local();
    let base = format!("http://127.0.0.1:{port}");
    run(&tool, 1, format!("{base}/set-cookie")).await;
    let mine = run(&tool, 1, format!("{base}/cookie")).await;
    assert!(mine.text.contains("cookie=sid=A1"), "{}", mine.text);
    let other = run(&tool, 2, format!("{base}/cookie")).await;
    assert!(!other.text.contains("sid=A1"), "{}", other.text);
}

// FR-br-23
#[tokio::test]
async fn a_403_without_a_browser_is_reported_as_it_is() {
    let port = serve(route).await;
    let tool = WebFetch::new(Arc::new(AllowAll)).local();
    let out = run(&tool, 1, format!("http://127.0.0.1:{port}/wall")).await;
    assert!(out.is_error && out.text.contains("403"), "{}", out.text);
}

// FR-br-23
#[tokio::test]
async fn a_site_that_refuses_a_program_is_read_in_the_bots_browser() {
    let Some((tool, browser)) = with_browser().await else {
        eprintln!("skipping: no Chromium found");
        return;
    };
    let port = serve(route).await;
    let out = run(&tool, 1, format!("http://127.0.0.1:{port}/wall")).await;
    assert!(!out.is_error, "{}", out.text);
    assert!(
        out.text.contains("the real page behind the wall"),
        "{}",
        out.text
    );
    assert!(out.text.contains(words::FETCH_VIA_BROWSER), "{}", out.text);
    browser.shutdown_all().await;
}

// FR-br-23
#[tokio::test]
async fn a_page_that_is_empty_until_its_scripts_run_is_read_in_the_browser() {
    let Some((tool, browser)) = with_browser().await else {
        eprintln!("skipping: no Chromium found");
        return;
    };
    let port = serve(route).await;
    let out = run(&tool, 1, format!("http://127.0.0.1:{port}/js")).await;
    assert!(out.text.contains("rendered by script"), "{}", out.text);
    assert!(out.text.contains(words::FETCH_VIA_BROWSER), "{}", out.text);
    browser.shutdown_all().await;
}

// FR-br-23
#[tokio::test]
async fn when_the_browser_is_refused_too_the_first_reason_is_kept() {
    let Some((tool, browser)) = with_browser().await else {
        eprintln!("skipping: no Chromium found");
        return;
    };
    let port = serve(route).await;
    let out = run(&tool, 1, format!("http://127.0.0.1:{port}/gone")).await;
    assert!(out.is_error && out.text.contains("403"), "{}", out.text);
    browser.shutdown_all().await;
}

// FR-set-35
#[tokio::test]
async fn the_browser_tool_is_ready_only_with_a_browser_installed() {
    let s = setup("browser-ready", 0).await;
    let gone = s.db.path().with_file_name("no-such-browser");
    let browser = Browser::new(s.db.clone(), Arc::new(AllowAll)).with_executable(gone);
    let check: Arc<dyn anybot_tools::PermitCheck> = Arc::new(anybot_tools::RefuseAll);
    let tools = browser.tools(&check);
    let tool = tools.iter().find(|t| t.name() == "browser").unwrap();
    assert!(!tool.ready());
    let here = s.db.path().to_path_buf();
    let browser = Browser::new(s.db, Arc::new(AllowAll)).with_executable(here);
    let tools = browser.tools(&check);
    assert!(
        tools
            .iter()
            .find(|t| t.name() == "browser")
            .unwrap()
            .ready()
    );
}

// 12-12 the user: with a desktop here, web pages are done in the browser on it; search and fetch stay
#[tokio::test]
async fn on_a_persons_desktop_the_own_browser_is_not_offered_but_search_and_fetch_are() {
    let s = setup("browser-desktop", 0).await;
    let here = s.db.path().to_path_buf();
    let browser = Browser::new(s.db, Arc::new(AllowAll))
        .with_executable(here)
        .on_a_desktop(true);
    let check: Arc<dyn anybot_tools::PermitCheck> = Arc::new(anybot_tools::RefuseAll);
    for tool in browser.tools(&check) {
        assert_eq!(tool.ready(), tool.name() != "browser", "{}", tool.name());
    }
}

// INV-watch-4: a watched page is read in a browser of its own, which leaves nothing behind
#[tokio::test]
async fn a_watched_page_that_needs_a_browser_is_read_in_one_of_its_own() {
    let Some((tool, browser)) = with_browser().await else {
        eprintln!("skipping: no Chromium found");
        return;
    };
    let port = serve(route).await;
    let at = |p: &str| format!("http://127.0.0.1:{port}{p}");
    assert_eq!(tool.look(&at("/js")).await.unwrap(), "rendered by script");
    let wall = tool.look(&at("/wall")).await.unwrap();
    assert_eq!(wall, "the real page behind the wall");
    assert_eq!(tool.look(&at("/gone")).await, Err(Unread::Status(403)));
    // it leaves for another site: neither read nor taken for a change
    assert_eq!(tool.look(&at("/leaves")).await, Err(Unread::Empty));
    assert!(!browser.alone_dir().exists());
    assert_eq!(browser.running().await, 0);
}
