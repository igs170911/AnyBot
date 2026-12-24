//! (provision.rs and prepared.rs are tested here.)
//! Getting the driver ready: shipped, downloaded and checked, pinned, and the reason when it cannot be.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use anybot_screen::test_support::FakeScreen;
use anybot_screen::{
    Backend, Entry, Manifest, NotReady, Opener, Pack, Prepared, Provision, Status, pinned,
};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The value, or stop the test (helpers are not test functions to clippy, so no `unwrap`).
fn ok<T, E: std::fmt::Debug>(r: Result<T, E>) -> T {
    match r {
        Ok(v) => v,
        Err(e) => unreachable!("{e:?}"),
    }
}

const FILE: &[u8] = b"pretend this is a driver";

fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// A web server of the test: one file, how often it was asked for, and what it answers.
struct Web {
    url: String,
    hits: Arc<AtomicUsize>,
    status: Arc<AtomicU16>,
    body: Arc<Mutex<Vec<u8>>>,
}

async fn web() -> Web {
    let listener = ok(tokio::net::TcpListener::bind("127.0.0.1:0").await);
    let url = format!("http://{}/driver", ok(listener.local_addr()));
    let w = Web {
        url,
        hits: Arc::default(),
        status: Arc::new(AtomicU16::new(200)),
        body: Arc::new(Mutex::new(FILE.to_vec())),
    };
    let (hits, status, body) = (w.hits.clone(), w.status.clone(), w.body.clone());
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            let (hits, status, body) = (hits.clone(), status.clone(), body.clone());
            tokio::spawn(async move {
                let mut buf = [0u8; 2048];
                let _ = sock.read(&mut buf).await;
                hits.fetch_add(1, Ordering::SeqCst);
                let code = status.load(Ordering::SeqCst);
                let body = body.lock().unwrap_or_else(PoisonError::into_inner).clone();
                let head = format!(
                    "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(head.as_bytes()).await;
                let _ = sock.write_all(&body).await;
                let _ = sock.shutdown().await;
            });
        }
    });
    w
}

fn dir(name: &str) -> PathBuf {
    let d = anybot_store::scratch::path("screen-tests", name);
    ok(std::fs::create_dir_all(&d));
    d
}

fn manifest(url: &str, version: &str) -> Manifest {
    Manifest {
        version: version.into(),
        entries: vec![Entry {
            os: "linux".into(),
            arch: "x86_64".into(),
            file: "driver".into(),
            pack: Pack::Plain,
            exe: "driver".into(),
            url: url.into(),
            sha256: sha(FILE),
        }],
    }
}

fn prov(d: &Path, shipped: Option<PathBuf>, m: Manifest) -> Provision {
    Provision::new(d.join("tools"), shipped, m).on("linux", "x86_64")
}

/// A provision whose driver file is there already, for a `Prepared` around a fake screen.
pub fn ready_provision(name: &str) -> Provision {
    let shipped = dir(name).join("shipped");
    ok(std::fs::create_dir_all(&shipped));
    ok(std::fs::write(shipped.join("driver"), FILE));
    prov(
        &dir(name),
        Some(shipped),
        manifest("http://127.0.0.1:1/x", "1"),
    )
}

async fn code(p: &Provision) -> String {
    p.ensure()
        .await
        .err()
        .map(|n: NotReady| n.code)
        .unwrap_or_default()
}

// FR-scr-21
#[tokio::test]
async fn the_driver_is_downloaded_once_into_the_tools_folder_and_checked() {
    let w = web().await;
    let d = dir("download");
    let p = prov(&d, None, manifest(&w.url, "1.2.3"));
    let path = p.ensure().await.unwrap();
    assert_eq!(path, d.join("tools/1.2.3/driver"));
    assert_eq!(std::fs::read(&path).unwrap(), FILE);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o755
        );
    }
    assert_eq!(p.ensure().await.unwrap(), path);
    assert_eq!(
        w.hits.load(Ordering::SeqCst),
        1,
        "the second time it is already there"
    );
}

// FR-scr-21
#[tokio::test]
async fn the_copy_shipped_with_the_program_is_used_and_nothing_is_downloaded() {
    let w = web().await;
    let d = dir("shipped");
    let shipped = d.join("shipped");
    std::fs::create_dir_all(&shipped).unwrap();
    std::fs::write(shipped.join("driver"), FILE).unwrap();
    let p = prov(&d, Some(shipped.clone()), manifest(&w.url, "1"));
    assert_eq!(p.ensure().await.unwrap(), shipped.join("driver"));
    assert_eq!(w.hits.load(Ordering::SeqCst), 0);
    // a shipped file that is not the pinned one is not trusted: it is fetched instead
    std::fs::write(shipped.join("driver"), b"something else").unwrap();
    assert_eq!(p.ensure().await.unwrap(), d.join("tools/1/driver"));
    assert_eq!(w.hits.load(Ordering::SeqCst), 1);
}

// FR-scr-21
#[tokio::test]
async fn a_download_with_the_wrong_checksum_is_thrown_away() {
    let w = web().await;
    *w.body.lock().unwrap() = b"tampered".to_vec();
    let d = dir("checksum");
    let p = prov(&d, None, manifest(&w.url, "1"));
    assert_eq!(code(&p).await, "bad_checksum");
    assert!(!d.join("tools/1/driver").exists() && !d.join("tools/1/driver.part").exists());
}

// FR-scr-22
#[tokio::test]
async fn only_the_pinned_version_is_used_whatever_else_is_in_the_folder() {
    let w = web().await;
    let d = dir("pinned");
    std::fs::create_dir_all(d.join("tools/0.9")).unwrap();
    std::fs::write(d.join("tools/0.9/driver"), FILE).unwrap();
    let p = prov(&d, None, manifest(&w.url, "2.0"));
    assert_eq!(p.ensure().await.unwrap(), d.join("tools/2.0/driver"));
    assert_eq!(
        w.hits.load(Ordering::SeqCst),
        1,
        "the older copy did not count"
    );
}

// FR-scr-24
#[tokio::test]
async fn a_platform_without_a_driver_and_a_failed_download_each_say_why() {
    let w = web().await;
    let d = dir("why");
    let other = Provision::new(d.join("tools"), None, manifest(&w.url, "1")).on("plan9", "mips");
    assert_eq!(code(&other).await, "no_driver");
    assert_eq!(
        code(&Provision::new(d.join("tools"), None, pinned()).on("plan9", "mips")).await,
        "no_driver"
    );
    w.status.store(404, Ordering::SeqCst);
    let p = prov(&d, None, manifest(&w.url, "1"));
    let why = p
        .ensure()
        .await
        .err()
        .map(|n| n.params["why"].as_str().unwrap_or("").to_owned());
    assert_eq!(why.as_deref(), Some("HTTP 404"));
    let dead = prov(&d, None, manifest("http://127.0.0.1:1/x", "1"));
    assert_eq!(code(&dead).await, "download_failed");
}

fn opener(fake: FakeScreen) -> Opener {
    Arc::new(move |_path| Ok(Arc::new(fake.clone()) as Arc<dyn Backend>))
}

// FR-scr-24
#[tokio::test]
async fn a_screen_that_could_not_get_ready_says_so_until_retried_and_then_works() {
    let w = web().await;
    w.status.store(500, Ordering::SeqCst);
    let d = dir("retry");
    let b = Prepared::new(
        prov(&d, None, manifest(&w.url, "1")),
        Some(opener(FakeScreen::demo())),
        || true,
    );
    let first = b.status().await;
    assert!(
        matches!(&first, Status::NotReady(n) if n.code == "download_failed"),
        "{first:?}"
    );
    w.status.store(200, Ordering::SeqCst);
    // it keeps its answer until it is asked to try again: no download on every action
    assert_eq!(b.status().await, first);
    assert_eq!(w.hits.load(Ordering::SeqCst), 1);
    assert_eq!(b.recheck().await, Status::Ready);
    assert!(b.shot().await.is_ok());
    assert_eq!(b.front().await.unwrap().program, "calc");
}

#[tokio::test]
async fn a_screen_that_failed_retries_automatically_after_cooldown() {
    let w = web().await;
    w.status.store(500, Ordering::SeqCst);
    let d = dir("auto-retry");
    let b = Prepared::new(
        prov(&d, None, manifest(&w.url, "1")),
        Some(opener(FakeScreen::demo())),
        || true,
    )
    .with_retry_cooldown(std::time::Duration::from_millis(20));
    assert!(matches!(
        b.status().await,
        Status::NotReady(n) if n.code == "download_failed"
    ));
    w.status.store(200, Ordering::SeqCst);
    tokio::time::sleep(std::time::Duration::from_millis(30)).await;
    assert_eq!(b.status().await, Status::Ready);
    assert!(b.shot().await.is_ok());
}

// FR-scr-24
#[tokio::test]
async fn without_a_desktop_or_an_adapter_it_says_so_and_does_nothing() {
    let w = web().await;
    let d = dir("noadapter");
    let none = Prepared::new(prov(&d, None, manifest(&w.url, "1")), None, || true);
    assert!(matches!(none.status().await, Status::NotReady(n) if n.code == "no_adapter"));
    assert!(none.shot().await.is_err());
    let headless = Prepared::new(
        prov(&d, None, manifest(&w.url, "1")),
        Some(opener(FakeScreen::demo())),
        || false,
    );
    assert!(matches!(headless.status().await, Status::NotReady(n) if n.code == "no_desktop"));
    assert_eq!(
        w.hits.load(Ordering::SeqCst),
        1,
        "only the one that had a desktop looked for the driver"
    );
}

// NFR-scr-5, NFR-scr-7
#[tokio::test]
async fn the_tool_works_the_same_over_any_backend() {
    use anybot_tools::PermitCheck;
    use anybot_tools::test_support::{AcceptAll, AllowAll, setup};
    let w = web().await;
    let d = dir("swap");
    let backend = Arc::new(Prepared::new(
        prov(&d, None, manifest(&w.url, "1")),
        Some(opener(FakeScreen::demo())),
        || true,
    ));
    let screen = anybot_screen::Screen::new(backend, Arc::new(AllowAll))
        .with_settle(std::time::Duration::ZERO);
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    let tool = screen.tools(&check).remove(0);
    let s = setup("screen-swap", 0).await;
    let (ctx, _stop) = s.ctx("c1");
    let out = tool
        .run(serde_json::json!({"action": "screenshot"}), ctx)
        .await;
    assert!(
        !out.is_error && out.text.contains("Open files"),
        "{}",
        out.text
    );
}

/// A `.tar.gz` holding `cua-driver` and a file beside it, built by hand.
fn tar_gz() -> Vec<u8> {
    let mut b = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    for (name, body) in [
        ("cua-driver", &b"driver"[..]),
        ("lib/side.txt", &b"side"[..]),
    ] {
        let mut h = tar::Header::new_gnu();
        h.set_size(body.len() as u64);
        h.set_mode(0o755);
        h.set_cksum();
        ok(b.append_data(&mut h, name, body));
    }
    ok(ok(b.into_inner()).finish())
}

// FR-scr-21
#[tokio::test]
async fn a_packed_driver_is_unpacked_once_with_the_files_beside_it() {
    let w = web().await;
    let pack = tar_gz();
    *w.body.lock().unwrap_or_else(PoisonError::into_inner) = pack.clone();
    let d = dir("packed");
    let m = Manifest {
        version: "9".into(),
        entries: vec![Entry {
            os: "linux".into(),
            arch: "x86_64".into(),
            file: "drv.tar.gz".into(),
            pack: Pack::TarGz,
            exe: "cua-driver".into(),
            url: w.url.clone(),
            sha256: sha(&pack),
        }],
    };
    let p = prov(&d, None, m);
    let exe = ok(p.ensure().await);
    assert!(exe.ends_with("cua-driver"));
    assert_eq!(ok(std::fs::read(&exe)), b"driver");
    assert_eq!(
        ok(std::fs::read(exe.with_file_name("lib").join("side.txt"))),
        b"side"
    );
    assert_eq!(ok(p.ensure().await), exe);
    assert_eq!(w.hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_prepared_screen_hands_every_call_to_the_backend_once_it_is_ready() {
    use anybot_screen::Act;
    let w = web().await;
    let d = dir("pass");
    let fake = FakeScreen::demo();
    let b = Prepared::new(
        prov(&d, None, manifest(&w.url, "1")),
        Some(opener(fake.clone())),
        || true,
    );
    // nothing is downloaded just to find out
    assert!(matches!(b.peek().await, Status::NotReady(n) if n.code == "not_checked"));
    assert_eq!(w.hits.load(Ordering::SeqCst), 0);
    let key = || Act::Key {
        combo: "a".to_owned(),
    };
    assert!(b.act(key()).await.is_ok());
    assert!(b.act_by_person(key()).await.is_ok());
    assert!(b.live().await.is_ok());
    assert_eq!(b.live_size().await, fake.live_size().await);
    assert!(b.cursor().is_none());
    let _ = b.find("Save").await;
    assert_eq!(b.peek().await, Status::Ready);
    assert_eq!(fake.acts().len(), 2);
    let headless = Prepared::new(
        prov(&d, None, manifest(&w.url, "1")),
        Some(opener(FakeScreen::demo())),
        || false,
    );
    assert!(matches!(headless.peek().await, Status::NotReady(n) if n.code == "no_desktop"));
    w.status.store(500, Ordering::SeqCst);
    let broken = Prepared::new(
        prov(&dir("pass2"), None, manifest(&w.url, "2")),
        Some(opener(FakeScreen::demo())),
        || true,
    );
    assert!(broken.act(key()).await.is_err());
    assert!(broken.find("Save").await.is_empty());
    assert!(broken.live_size().await.is_none());
    assert!(broken.cursor().is_none());
    assert!(matches!(broken.peek().await, Status::NotReady(n) if n.code == "download_failed"));
}
