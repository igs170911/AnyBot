//! Getting a browser when the machine has none: the order, the card, what is remembered.

use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

use anybot_tools::test_support::{AllowAll, setup};
use anybot_tools::{Questions, ToolContext};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::*;

fn nothing() -> Option<PathBuf> {
    None
}

fn is_ok<T, E: std::fmt::Debug>(r: std::result::Result<T, E>) -> T {
    match r {
        Ok(v) => v,
        Err(e) => unreachable!("{e:?}"),
    }
}

/// A zip with a program in the folder Chrome for Testing uses.
fn fake_zip() -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    let mut z = zip::ZipWriter::new(&mut out);
    let opts = zip::write::SimpleFileOptions::default().unix_permissions(0o755);
    is_ok(z.start_file("chrome-linux64/chrome", opts));
    is_ok(z.write_all(b"#!/bin/sh\n"));
    is_ok(z.finish());
    out.into_inner()
}

/// Serve `body` to every request on a port of this machine; its address.
async fn serve(body: Vec<u8>) -> String {
    let listener = is_ok(tokio::net::TcpListener::bind("127.0.0.1:0").await);
    let port = is_ok(listener.local_addr()).port();
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = listener.accept().await else {
                return;
            };
            let body = body.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 2048];
                let _ = s.read(&mut buf).await;
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(head.as_bytes()).await;
                let _ = s.write_all(&body).await;
            });
        }
    });
    format!("http://127.0.0.1:{port}/chrome.zip")
}

fn pin_of(url: String, zip: &[u8]) -> Pin {
    let sum: &'static str = Box::leak(format!("{:x}", Sha256::digest(zip)).into_boxed_str());
    Pin {
        plat: "linux64",
        version: "1.2.3",
        url,
        sha256: sum,
        size: zip.len() as u64,
    }
}

struct Rig {
    browser: Browser,
    ctx: ToolContext,
    thread: i64,
    questions: Questions,
    _stop: tokio::sync::watch::Sender<bool>,
}

async fn rig(name: &str, with_cards: bool, pin: Option<Pin>) -> Rig {
    let s = setup(&format!("provide-{name}"), 0).await;
    let questions = Questions::default();
    let mut browser = Browser::new(s.db.clone(), Arc::new(AllowAll)).with_finder(nothing);
    if with_cards {
        browser = browser.with_questions(questions.clone());
    }
    if let Some(p) = pin {
        browser = browser.with_pin(p);
    }
    let (ctx, stop) = s.ctx("call-1");
    Rig {
        browser,
        ctx,
        thread: s.thread,
        questions,
        _stop: stop,
    }
}

impl Rig {
    /// Answer the card of this thread with `text` as soon as it is shown.
    fn answer(&self, text: String) -> tokio::task::JoinHandle<()> {
        let (q, thread) = (self.questions.clone(), self.thread);
        tokio::spawn(async move {
            for _ in 0..200 {
                if q.answer(thread, text.clone()) {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
    }

    async fn get(&self) -> Result<PathBuf> {
        match tokio::time::timeout(
            Duration::from_secs(20),
            self.browser.ensure_executable(&self.ctx),
        )
        .await
        {
            Ok(r) => r,
            Err(_) => Err(Error::Other("hung on a card nobody answers".into())),
        }
    }
}

fn download_choice(pin: &Pin) -> String {
    Way::Download(pin.clone()).choice()
}

// FR-br-1
#[tokio::test]
async fn without_cards_or_a_download_the_old_error_stays() {
    let r = rig("plain", false, None).await;
    assert!(matches!(r.get().await, Err(Error::NoBrowser)));
    let zip = fake_zip();
    let r = rig(
        "nocards",
        false,
        Some(pin_of("http://127.0.0.1:1/x".into(), &zip)),
    )
    .await;
    assert!(matches!(r.get().await, Err(Error::NoBrowser)));
}

// FR-br-1
#[tokio::test]
async fn the_machines_own_browser_comes_first_without_asking() {
    let zip = fake_zip();
    let url = serve(zip.clone()).await;
    let r = rig("own", true, Some(pin_of(url, &zip))).await;
    let here = r.ctx.db.path().to_path_buf();
    let browser = r.browser.clone().with_executable(here.clone());
    assert_eq!(is_ok(browser.ensure_executable(&r.ctx).await), here);
    // a program given and then missing is not replaced by a download
    let gone = here.with_file_name("no-such-browser");
    let browser = r.browser.clone().with_executable(gone);
    assert!(matches!(
        browser.ensure_executable(&r.ctx).await,
        Err(Error::NoBrowser)
    ));
}

// FR-br-1
#[tokio::test]
async fn an_already_downloaded_browser_is_used_without_asking() {
    let zip = fake_zip();
    let r = rig(
        "have",
        true,
        Some(pin_of("http://127.0.0.1:1/x".into(), &zip)),
    )
    .await;
    let folder = r.browser.browsers_dir().join("0.9-linux64/chrome-linux64");
    is_ok(std::fs::create_dir_all(&folder));
    is_ok(std::fs::write(folder.join("chrome"), b"x"));
    assert_eq!(is_ok(r.get().await), folder.join("chrome"));
    assert!(r.browser.could_get());
}

// FR-br-1
#[tokio::test]
async fn answering_download_fetches_the_pinned_zip_and_remembers_it() {
    let zip = fake_zip();
    let url = serve(zip.clone()).await;
    let pin = pin_of(url, &zip);
    let r = rig("download", true, Some(pin.clone())).await;
    assert!(r.browser.could_get());
    let reply = r.answer(download_choice(&pin));
    let exe = is_ok(r.get().await);
    let _ = reply.await;
    assert!(
        exe.ends_with("1.2.3-linux64/chrome-linux64/chrome"),
        "{exe:?}"
    );
    assert!(exe.is_file());
    // nothing but the unpacked folder is left in browsers/
    let left: Vec<_> = is_ok(std::fs::read_dir(r.browser.browsers_dir()))
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left, ["1.2.3-linux64"]);
    assert_eq!(r.browser.remembered().await.as_deref(), Some("download"));
    // the choice is remembered: with the download gone, nobody is asked, it is fetched again
    is_ok(std::fs::remove_dir_all(
        r.browser.browsers_dir().join("1.2.3-linux64"),
    ));
    assert_eq!(is_ok(r.get().await), exe);
}

// FR-br-1
#[tokio::test]
async fn answering_not_now_gets_nothing_and_asks_again_next_time() {
    let zip = fake_zip();
    let pin = pin_of("http://127.0.0.1:1/x".into(), &zip);
    let r = rig("skip", true, Some(pin)).await;
    for _ in 0..2 {
        let reply = r.answer(skip_choice());
        let got = r.get().await;
        let _ = reply.await;
        let Err(Error::Other(text)) = got else {
            unreachable!("{got:?}");
        };
        assert_eq!(text, words::NO_BROWSER_SKIPPED);
        assert_eq!(r.browser.remembered().await.as_deref(), Some("ask"));
    }
}

// FR-br-1
#[tokio::test]
async fn a_download_with_the_wrong_checksum_is_refused_and_leaves_nothing() {
    let zip = fake_zip();
    let url = serve(zip.clone()).await;
    let mut pin = pin_of(url, &zip);
    pin.sha256 = "0000000000000000000000000000000000000000000000000000000000000000";
    let r = rig("badsum", true, Some(pin.clone())).await;
    let reply = r.answer(download_choice(&pin));
    let got = r.get().await;
    let _ = reply.await;
    assert!(matches!(got, Err(Error::Other(_))), "{got:?}");
    assert_eq!(chrome::downloaded(&r.browser.browsers_dir()), None);
    let files = std::fs::read_dir(r.browser.browsers_dir()).map_or(0, |d| d.count());
    assert_eq!(files, 0);
}

// FR-br-1
#[tokio::test]
async fn the_card_offers_the_system_browser_and_remembers_the_choice() {
    let r = rig("system", true, None).await;
    let browser = r
        .browser
        .clone()
        .with_system_endpoint(false, "ws://127.0.0.1:1/session");
    assert!(browser.could_get());
    let system = Way::System(Kind::Firefox).choice();
    assert!(system.contains("browser_get_system") && system.contains("Firefox"));
    let reply = r.answer(system);
    let got = browser.pick(&r.ctx).await;
    let _ = reply.await;
    assert!(matches!(got, Ok(Got::System(Kind::Firefox))));
    assert_eq!(r.browser.remembered().await.as_deref(), Some("system"));
    // remembered: nobody is asked now
    assert!(matches!(
        browser.pick(&r.ctx).await,
        Ok(Got::System(Kind::Firefox))
    ));
    // and it is not a program for the Chromium path
    assert!(matches!(
        browser.ensure_executable(&r.ctx).await,
        Err(Error::NoBrowser)
    ));
}

// FR-br-1
#[tokio::test]
async fn installing_from_the_system_card_downloads_the_same_zip_and_remembers_it() {
    let zip = fake_zip();
    let url = serve(zip.clone()).await;
    let pin = pin_of(url, &zip);
    let r = rig("install", false, Some(pin.clone())).await;
    assert_eq!(r.browser.chromium_mb(), Some(pin.size.div_ceil(1_000_000)));
    let exe = is_ok(r.browser.install_chromium().await);
    assert!(exe.is_file(), "{exe:?}");
    assert_eq!(r.browser.executable(), Some(exe));
    assert_eq!(r.browser.remembered().await.as_deref(), Some("download"));
}
