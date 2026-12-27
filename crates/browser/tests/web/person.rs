//! The person's own Chrome (`pool/person.rs`): the Bot works in windows of its own there, and nothing else of it is
//! touched. A Chromium started here with a page open stands in for theirs.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use anybot_browser::Browser;
use serde_json::{Value, json};

use super::common::{Call, Recorder, Site, browser_or_skip, click, temp_profile};

/// A browser the person has open, at a page of theirs.
struct Theirs {
    child: Child,
    dir: PathBuf,
}

impl Drop for Theirs {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Theirs {
    async fn open(exe: &PathBuf, name: &str, page: &str) -> Self {
        let dir = temp_profile(name);
        assert!(std::fs::create_dir_all(&dir).is_ok());
        let mut cmd = Command::new(exe);
        cmd.args([
            "--headless=new",
            "--remote-debugging-port=0",
            "--no-first-run",
        ])
        .arg(format!("--user-data-dir={}", dir.display()))
        .args(["--no-sandbox", "--window-size=1000,700", page])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
        let Ok(child) = cmd.spawn() else {
            unreachable!("start their browser")
        };
        let theirs = Self { child, dir };
        for _ in 0..100 {
            if theirs.pages().await.iter().any(|u| u == page) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        theirs
    }

    /// The addresses of the pages open in it.
    async fn pages(&self) -> Vec<String> {
        self.told("url").await
    }

    /// The address or the title of every page open in it.
    async fn told(&self, what: &str) -> Vec<String> {
        let file = std::fs::read_to_string(self.dir.join("DevToolsActivePort")).unwrap_or_default();
        let mut lines = file.lines();
        let at = format!(
            "ws://127.0.0.1:{}{}",
            lines.next().unwrap_or("1"),
            lines.next().unwrap_or("/")
        );
        let Ok(cdp) = anybot_browser::Cdp::connect(&at).await else {
            return Vec::new();
        };
        let got = cdp.call("Target.getTargets", json!({}), None).await;
        let got = got.unwrap_or_default();
        let all = got["targetInfos"].as_array().cloned().unwrap_or_default();
        all.iter()
            .filter(|t| t["type"] == "page")
            .map(|t| t[what].as_str().unwrap_or_default().to_owned())
            .collect()
    }
}

fn on_theirs(b: Browser, theirs: &Theirs) -> Browser {
    b.on_a_desktop(true)
        .with_person_dirs(vec![theirs.dir.clone()])
}

// INV-br-5
#[tokio::test]
async fn the_bot_works_in_windows_of_its_own_in_the_persons_chrome_and_leaves_the_rest() {
    let Some(exe) = browser_or_skip("person_chrome") else {
        return;
    };
    let site = Site::start().await;
    let mine = site.url("index.html");
    let theirs = Theirs::open(&exe, "person-chrome", &mine).await;
    let c = Call::on("person_chrome", exe, Recorder::new("next.html"), |b| {
        on_theirs(b, &theirs)
    })
    .await;
    for _ in 0..2 {
        let out = c
            .run(json!({"action": "open", "url": site.url("popup.html")}))
            .await;
        assert!(
            !out.is_error && out.text.contains("Sign in"),
            "{}",
            out.text
        );
        assert_eq!(theirs.pages().await.len(), 2);
        // it lists only the Bot's own page
        let tabs = c.run(json!({"action": "tabs"})).await.text;
        assert!(!tabs.contains("index.html"), "{tabs}");
        let page = c.page().await;
        // the page is as wide as its window: nothing of it is cut off in front of the person
        let wide = page.evaluate("innerWidth <= outerWidth").await;
        assert_eq!(wide.ok(), Some(Value::Bool(true)));
        // a page it opens is the Bot's too
        click(&page, &spot(&page, "blank").await).await;
        until(&theirs, 3).await;
        for _ in 0..50 {
            if c.browser().tabs(&c.setup.ctx("t").0).await.len() == 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert_eq!(c.browser().tabs(&c.setup.ctx("t").0).await.len(), 2);
        // the turn is over: its windows go, the person's page and their browser stay, and so does the connection
        c.end().await;
        until(&theirs, 1).await;
        assert_eq!(theirs.pages().await, std::slice::from_ref(&mine));
        assert_eq!(c.browser().running().await, 1);
    }
    // a page the rules refuse is not shown when a page opens it by itself: its request is stopped, or it is closed
    c.run(json!({"action": "open", "url": site.url("popup.html")}))
        .await;
    c.run(json!({"action": "click", "text": "Sign in"})).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    let left = theirs.told("title").await;
    assert!(!left.iter().any(|t| t == "Next page"), "{left:?}");
    // AnyBot stops: what the Bot had open goes, their browser does not
    c.browser().shutdown_all().await;
    until(&theirs, 1).await;
    assert_eq!(theirs.pages().await, [mine]);
}

async fn spot(page: &anybot_browser::Page, id: &str) -> Value {
    let js = format!(
        "(() => {{ const r = document.getElementById('{id}').getBoundingClientRect(); return {{x: r.x + r.width / 2, y: r.y + r.height / 2}}; }})()"
    );
    page.evaluate(&js).await.unwrap_or_default()
}

async fn until(theirs: &Theirs, n: usize) {
    for _ in 0..50 {
        if theirs.pages().await.len() == n {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test]
async fn the_tool_is_offered_only_while_the_person_lets_their_chrome_be_driven() {
    let Some(exe) = browser_or_skip("person_offer") else {
        return;
    };
    let site = Site::start().await;
    let theirs = Theirs::open(&exe, "person-offer", &site.url("index.html")).await;
    let c = Call::on("person_offer", exe, Recorder::new(""), |b| {
        on_theirs(b, &theirs)
    })
    .await;
    assert_eq!(c.browser().person_chrome(), Some(true));
    assert!(c.tool.ready());
    c.run(json!({"action": "open", "url": site.url("form.html")}))
        .await;
    drop(theirs);
    tokio::time::sleep(Duration::from_millis(300)).await;
    // they quit it: the tool is gone, and a call that comes all the same says what to do instead
    assert_eq!(c.browser().person_chrome(), Some(false));
    assert!(!c.tool.ready());
    let out = c
        .run(json!({"action": "open", "url": site.url("form.html")}))
        .await;
    assert!(
        out.is_error && out.text.contains("computer"),
        "{}",
        out.text
    );
}

#[tokio::test]
async fn a_download_lands_in_the_work_folder_from_the_persons_chrome_too() {
    let Some(exe) = browser_or_skip("person_download") else {
        return;
    };
    let site = Site::start().await;
    let theirs = Theirs::open(&exe, "person-download", &site.url("index.html")).await;
    let c = Call::on("person_download", exe, Recorder::new(""), |b| {
        on_theirs(b, &theirs)
    })
    .await;
    let work = c.work_folder("person-download").await;
    c.run(json!({"action": "open", "url": site.url("form.html")}))
        .await;
    let out = c
        .run(json!({"action": "download", "url": site.url("file.txt"), "path": "got.txt"}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    assert!(work.join("got.txt").is_file());
}

/// `from=<n>` in what the model reads.
fn goes_on(text: &str) -> Option<u64> {
    let rest = text.split("from=").nth(1)?;
    let n: String = rest.chars().take_while(char::is_ascii_digit).collect();
    n.parse().ok()
}

// a page longer than one read is read to its end, its table too, and what is in sight always has its numbers
#[tokio::test]
async fn a_very_long_page_is_read_to_its_end() {
    let Some(exe) = browser_or_skip("read_to_end") else {
        return;
    };
    let site = Site::start().await;
    let c = Call::new("read_to_end", exe).await;
    let mut said = c
        .run(json!({"action": "open", "url": site.url("very-long.html")}))
        .await
        .text;
    assert!(said.contains("Buy 0」") && !said.contains("Buy 900」"));
    // the agent hands over so much of a result and drops the rest, the elements first
    assert!(!anybot_tools::clipped(&said) && said.contains("還有"));
    let mut reads = 0;
    while let Some(from) = goes_on(&said) {
        reads += 1;
        assert!(reads < 20, "it never ends");
        said = c.run(json!({"action": "read", "from": from})).await.text;
    }
    assert!(reads > 0 && said.contains("the very end"));
    let mut rows = 0;
    let mut from = Some(0);
    while let Some(at) = from {
        let part = c
            .run(json!({"action": "read", "mode": "table", "from": at}))
            .await
            .text;
        rows += part.matches("Item ").count();
        from = goes_on(&part);
    }
    assert_eq!(rows, 1000);
    let found = c
        .run(json!({"action": "read", "mode": "find", "query": "Buy 990"}))
        .await;
    assert!(found.text.contains("「Buy 990」"), "{}", found.text);
    c.run(json!({"action": "scroll", "direction": "bottom"}))
        .await;
    let down = c.run(json!({"action": "read", "mode": "elements"})).await;
    assert!(down.text.contains("Buy 999」"), "{}", down.text);
    c.end().await;
}
