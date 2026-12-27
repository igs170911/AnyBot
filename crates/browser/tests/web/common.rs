//! A local web server for the fixture pages and the way tests find a browser.

use std::path::{Path, PathBuf};

use std::sync::Arc;

use anybot_browser::Browser;
use anybot_store::NewBot;
use anybot_tools::test_support::{AcceptAll, AllowAll, Setup};
use anybot_tools::{PermitCheck, Tool, ToolContext};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// The value, or stop the test with `what` (helpers are not test functions to clippy, so no `unwrap`).
pub fn ok<T, E: std::fmt::Debug>(r: Result<T, E>, what: &str) -> T {
    match r {
        Ok(v) => v,
        Err(e) => unreachable!("{what}: {e:?}"),
    }
}

/// Playwright's Chromium if it is downloaded, else a browser found on the usual paths.
pub fn test_browser() -> Option<PathBuf> {
    let cache = std::env::home_dir()?.join(".cache/ms-playwright");
    let mut found: Vec<PathBuf> = std::fs::read_dir(cache)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("chromium-"))
        .map(|e| e.path().join("chrome-linux64/chrome"))
        .filter(|p| p.is_file())
        .collect();
    found.sort();
    found.pop().or_else(anybot_browser::find_browser)
}

/// The browser to test with, or a printed reason to skip.
pub fn browser_or_skip(test: &str) -> Option<PathBuf> {
    let found = test_browser();
    if found.is_none() {
        eprintln!("skipping {test}: no Chromium found (install Playwright's or a system one)");
    }
    found
}

/// The browser of a test: starts `exe`, tabs are guarded by a gate that allows everything.
pub fn browser_of(setup: &Setup, exe: PathBuf) -> Browser {
    Browser::new(setup.db.clone(), Arc::new(AllowAll)).with_executable(exe)
}

/// A second Bot in the same database, and the context of its calls.
pub async fn second_ctx(setup: &Setup) -> ToolContext {
    let bot = ok(
        setup
            .db
            .create_bot(NewBot {
                name: "Second".into(),
                description: String::new(),
                instructions: String::new(),
                face: anybot_core::face_from_name("Second"),
                pinned: false,
                sort: None,
                group_id: None,
            })
            .await,
        "create the second Bot",
    );
    let thread = ok(setup.db.thread_for_bot(bot.id).await, "thread").map_or(0, |t| t.id);
    let (mut ctx, _) = setup.ctx("call-b");
    ctx.bot_id = bot.id;
    ctx.thread_id = thread;
    ctx
}

/// A fresh folder for a browser profile under `target/`.
pub fn temp_profile(name: &str) -> PathBuf {
    anybot_store::scratch::path("browser-tests", name)
}

/// The fixture pages served over HTTP on a free local port.
pub struct Site {
    /// `http://127.0.0.1:<port>`
    pub base: String,
}

fn reply(status: &str, headers: &[(&str, &str)], body: &[u8]) -> Vec<u8> {
    let mut out = format!("HTTP/1.1 {status}\r\nConnection: close\r\n").into_bytes();
    for (k, v) in headers {
        out.extend_from_slice(format!("{k}: {v}\r\n").as_bytes());
    }
    out.extend_from_slice(format!("Content-Length: {}\r\n\r\n", body.len()).as_bytes());
    out.extend_from_slice(body);
    out
}

fn answer(path: &str) -> Vec<u8> {
    let path = path.split('?').next().unwrap_or("/");
    match path {
        "/go-metadata" => reply(
            "302 Found",
            &[("Location", "http://169.254.169.254/latest/meta-data/")],
            b"",
        ),
        "/set-cookie" => reply(
            "200 OK",
            &[
                ("Set-Cookie", "sid=A1; Max-Age=3600; Path=/"),
                ("Content-Type", "text/html"),
            ],
            b"<title>cookie set</title>",
        ),
        "/redirect" => reply("302 Found", &[("Location", "/next.html")], b""),
        "/big5" => reply(
            "200 OK",
            &[("Content-Type", "text/html; charset=big5")],
            &[
                b"<html><body><p>".as_slice(),
                &[0xA7, 0x41, 0xA6, 0x6E], // 你好
                b"</p></body></html>",
            ]
            .concat(),
        ),
        _ => {
            let name = match path {
                "/" => "index.html",
                // where a new post is written: every post of an account goes out from this one address
                "/compose/post" => "reply.html",
                _ => &path[1..],
            };
            let file = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(name);
            match std::fs::read(&file) {
                Ok(body) => {
                    let kind = if name.ends_with(".txt") {
                        "text/plain"
                    } else {
                        "text/html; charset=utf-8"
                    };
                    reply("200 OK", &[("Content-Type", kind)], &body)
                }
                Err(_) => reply("404 Not Found", &[], b"not found"),
            }
        }
    }
}

impl Site {
    /// Start serving; the server lives as long as the test's runtime.
    pub async fn start() -> Self {
        let listener = ok(TcpListener::bind("127.0.0.1:0").await, "bind");
        let base = format!("http://{}", ok(listener.local_addr(), "local address"));
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 8192];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let head = String::from_utf8_lossy(&buf[..n]).into_owned();
                    let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
                    let _ = sock.write_all(&answer(&path)).await;
                    let _ = sock.shutdown().await;
                });
            }
        });
        Self { base }
    }

    /// The address of a page.
    pub fn url(&self, page: &str) -> String {
        format!("{}/{page}", self.base)
    }
}

/// One Bot's calls of the `browser` tool in one turn, with a gate that allows everything.
pub struct Call {
    pub setup: Setup,
    browser: Browser,
    pub tool: Arc<dyn Tool>,
    ctx: ToolContext,
    _stop: tokio::sync::watch::Sender<bool>,
    count: std::sync::atomic::AtomicU32,
}

impl Call {
    pub async fn new(name: &str, exe: PathBuf) -> Self {
        Self::with_gate(name, exe, Arc::new(AllowAll)).await
    }

    /// Like `new`, with `gate` judging the steps the browser asks about.
    pub async fn with_gate(name: &str, exe: PathBuf, gate: Arc<dyn anybot_tools::Gate>) -> Self {
        Self::with_vault(name, exe, gate, false).await
    }

    /// Like `with_gate`; with `vault`, `type` can fill saved secrets (the key is a `master.key` next to the database).
    pub async fn with_vault(
        name: &str,
        exe: PathBuf,
        gate: Arc<dyn anybot_tools::Gate>,
        vault: bool,
    ) -> Self {
        let setup = anybot_tools::test_support::setup(&format!("call-{name}"), 0).await;
        let mut browser = Browser::new(setup.db.clone(), gate).with_executable(exe);
        if vault {
            let dir = ok(
                setup
                    .db
                    .path()
                    .parent()
                    .map(Path::to_path_buf)
                    .ok_or("no folder"),
                "the database folder",
            );
            let source = Arc::new(anybot_store::FileSource::new(&dir));
            browser = browser.with_vault(anybot_store::Vault::new(source));
        }
        Self::of(setup, browser)
    }

    /// Like `new`, with the check before publishing and the cards it asks through.
    pub async fn with_check(
        name: &str,
        exe: PathBuf,
        check: Arc<dyn anybot_tools::PostCheck>,
        questions: anybot_tools::Questions,
    ) -> Self {
        let setup = anybot_tools::test_support::setup(&format!("call-{name}"), 0).await;
        let browser = Browser::new(setup.db.clone(), Arc::new(AllowAll))
            .with_executable(exe)
            .with_post_check(check)
            .with_questions(questions);
        Self::of(setup, browser)
    }

    /// Like `with_gate`, with the browser made as `how` says.
    pub async fn on(
        name: &str,
        exe: PathBuf,
        gate: Arc<dyn anybot_tools::Gate>,
        how: impl FnOnce(Browser) -> Browser,
    ) -> Self {
        let setup = anybot_tools::test_support::setup(&format!("call-{name}"), 0).await;
        let browser = how(Browser::new(setup.db.clone(), gate).with_executable(exe));
        Self::of(setup, browser)
    }

    fn of(setup: Setup, browser: Browser) -> Self {
        let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
        let tool = browser.tools(&check).remove(0);
        let (ctx, stop) = setup.ctx("call");
        Self {
            setup,
            browser,
            tool,
            ctx,
            _stop: stop,
            count: std::sync::atomic::AtomicU32::new(0),
        }
    }

    /// Run the tool with `args`.
    pub async fn run(&self, args: serde_json::Value) -> anybot_tools::ToolOutput {
        let n = self
            .count
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut ctx = self.ctx.clone();
        ctx.call_id = format!("call-{n}");
        self.tool.run(args, ctx).await
    }

    /// Make the Bot's work folder a fresh one under `target/` and return it.
    pub async fn work_folder(&self, name: &str) -> PathBuf {
        let dir = temp_profile(&format!("work-{name}"));
        ok(std::fs::create_dir_all(&dir), "create the work folder");
        ok(
            self.setup
                .db
                .set_setting(
                    "bot.work_dir",
                    anybot_store::Target::Bot(self.setup.bot),
                    serde_json::Value::from(dir.to_string_lossy().into_owned()),
                    "test",
                )
                .await,
            "set the work folder",
        );
        dir
    }

    /// The browser this call runs in.
    pub fn browser(&self) -> &Browser {
        &self.browser
    }

    /// The current tab.
    pub async fn page(&self) -> anybot_browser::Page {
        ok(self.browser.page(&self.ctx, None).await, "current tab")
    }

    /// End the turn: tabs and browser close.
    pub async fn end(&self) {
        self.browser
            .end_turn(anybot_browser::Owner::of(&self.ctx))
            .await;
    }

    /// Width and height of the picture a screenshot result points to.
    pub fn shot_size(&self, out: &anybot_tools::ToolOutput) -> (u32, u32) {
        let sha = out
            .detail
            .as_ref()
            .and_then(|d| d.pointer("/file/sha256"))
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let bytes = ok(
            std::fs::read(self.setup.db.files_folder().join(sha)),
            "read the stored screenshot",
        );
        ok(
            anybot_browser::png_size(&bytes)
                .or_else(|| jpeg_size(&bytes))
                .ok_or("not a png or jpeg"),
            "picture header",
        )
    }
}

/// Width and height of a JPEG, from its start-of-frame marker.
fn jpeg_size(b: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    while at + 9 < b.len() && b.starts_with(&[0xff, 0xd8]) {
        if b[at] != 0xff {
            return None;
        }
        let marker = b[at + 1];
        let len = usize::from(u16::from_be_bytes([b[at + 2], b[at + 3]]));
        if matches!(marker, 0xc0..=0xc2) {
            let h = u32::from(u16::from_be_bytes([b[at + 5], b[at + 6]]));
            let w = u32::from(u16::from_be_bytes([b[at + 7], b[at + 8]]));
            return Some((w, h));
        }
        at += 2 + len;
    }
    None
}

/// A gate that writes down what it is asked and refuses the calls whose arguments contain `deny`.
pub struct Recorder {
    pub seen: std::sync::Mutex<Vec<anybot_tools::GateCall>>,
    pub deny: &'static str,
}

impl anybot_tools::Gate for Recorder {
    fn check<'a>(
        &'a self,
        call: &'a anybot_tools::GateCall,
    ) -> anybot_tools::BoxFuture<'a, anybot_tools::Verdict> {
        if let Ok(mut s) = self.seen.lock() {
            s.push(call.clone());
        }
        let denied = !self.deny.is_empty() && call.args.to_string().contains(self.deny);
        Box::pin(async move {
            if denied {
                anybot_tools::Verdict::Deny("refused for the test".to_owned())
            } else {
                anybot_tools::Verdict::Allow(anybot_tools::Permit::unchecked())
            }
        })
    }
}

impl Recorder {
    pub fn new(deny: &'static str) -> Arc<Self> {
        Arc::new(Self {
            seen: std::sync::Mutex::new(Vec::new()),
            deny,
        })
    }

    /// The `args` of every call asked so far, as text.
    pub fn asked(&self) -> Vec<String> {
        self.seen
            .lock()
            .map(|s| s.iter().map(|c| format!("{}:{}", c.tool, c.args)).collect())
            .unwrap_or_default()
    }
}

/// The person clicks (a press and a release of the left button) at `at` (`{x, y}`) in the tab.
pub async fn click(page: &anybot_browser::Page, at: &serde_json::Value) {
    for kind in ["down", "up"] {
        let ev = serde_json::json!({"type": kind, "x": at["x"], "y": at["y"], "button": "left", "count": 1});
        ok(anybot_browser::send_input(page, &ev).await, "click");
    }
}
