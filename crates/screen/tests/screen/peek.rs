//! Looking at the screen tool for the machines page must not ask the driver every time (a slow driver made the page slow).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use anybot_screen::test_support::FakeScreen;
use anybot_screen::{Backend, Entry, Manifest, Opener, Pack, Prepared, Provision, Status};
use anybot_tools::BoxFuture;
use sha2::{Digest, Sha256};

const FILE: &[u8] = b"pretend this is a driver";
const SLOW: Duration = Duration::from_millis(150);

/// A screen whose driver takes a while to answer `status`, and counts the questions.
#[derive(Clone)]
struct SlowStatus {
    inner: FakeScreen,
    asked: Arc<AtomicUsize>,
}

impl Backend for SlowStatus {
    fn status(&self) -> BoxFuture<'_, Status> {
        Box::pin(async move {
            self.asked.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(SLOW).await;
            self.inner.status().await
        })
    }
    fn shot(&self) -> BoxFuture<'_, anybot_screen::Result<anybot_screen::Shot>> {
        self.inner.shot()
    }
    fn front(&self) -> BoxFuture<'_, anybot_screen::Result<anybot_screen::App>> {
        self.inner.front()
    }
    fn act(&self, act: anybot_screen::Act) -> BoxFuture<'_, anybot_screen::Result<()>> {
        self.inner.act(act)
    }
}

fn prepared(name: &str, slow: &SlowStatus) -> Prepared {
    let d = anybot_store::scratch::path("screen-tests", name);
    let shipped = d.join("shipped");
    std::fs::create_dir_all(&shipped).unwrap_or_default();
    std::fs::write(shipped.join("driver"), FILE).unwrap_or_default();
    let manifest = Manifest {
        version: "1".into(),
        entries: vec![Entry {
            os: "linux".into(),
            arch: "x86_64".into(),
            file: "driver".into(),
            pack: Pack::Plain,
            exe: "driver".into(),
            url: "http://127.0.0.1:1/x".into(),
            sha256: format!("{:x}", Sha256::digest(FILE)),
        }],
    };
    let provision = Provision::new(d.join("tools"), Some(shipped), manifest).on("linux", "x86_64");
    let backend = slow.clone();
    let open: Opener = Arc::new(move |_| Ok(Arc::new(backend.clone()) as Arc<dyn Backend>));
    Prepared::new(provision, Some(open), || true)
}

// INV-screen-8
#[tokio::test]
async fn peeking_at_a_ready_screen_does_not_ask_the_driver_each_time() {
    let slow = SlowStatus {
        inner: FakeScreen::demo(),
        asked: Arc::new(AtomicUsize::new(0)),
    };
    let screen = prepared("peek-cache", &slow);
    assert_eq!(screen.status().await, Status::Ready);
    let asked = slow.asked.load(Ordering::SeqCst);
    let start = Instant::now();
    for _ in 0..20 {
        assert_eq!(screen.peek().await, Status::Ready);
    }
    assert!(
        start.elapsed() < SLOW,
        "20 peeks took {:?}",
        start.elapsed()
    );
    assert_eq!(slow.asked.load(Ordering::SeqCst), asked);
}

#[tokio::test]
async fn a_peek_follows_the_screen_when_it_changes_and_after_a_recheck() {
    let slow = SlowStatus {
        inner: FakeScreen::demo(),
        asked: Arc::new(AtomicUsize::new(0)),
    };
    let screen = prepared("peek-follow", &slow).with_peek_age(Duration::from_millis(20));
    assert_eq!(screen.status().await, Status::Ready);
    slow.inner
        .set_status(Status::NotReady(anybot_screen::NotReady::new(
            "mac_permission",
        )));
    tokio::time::sleep(Duration::from_millis(40)).await;
    // a stale answer is given at once and renewed in the background
    assert_eq!(screen.peek().await, Status::Ready);
    tokio::time::sleep(SLOW * 3).await;
    assert!(matches!(screen.peek().await, Status::NotReady(n) if n.code == "mac_permission"));
    slow.inner.set_status(Status::Ready);
    assert_eq!(screen.recheck().await, Status::Ready);
    assert_eq!(screen.peek().await, Status::Ready);
}
