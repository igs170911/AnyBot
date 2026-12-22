//! A desktop that ends while somebody looks at it, or starts after AnyBot did, is found again (INV-live-4).

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anybot_screen::test_support::FakeScreen;
use anybot_screen::{
    Act, App, Backend, Cua, Entry, Error, Frame, Manifest, Native, NotReady, Opener, Pack,
    Prepared, Provision, Result, Shoot, Shot, Status,
};
use anybot_tools::BoxFuture;
use sha2::{Digest, Sha256};

const FILE: &[u8] = b"pretend this is a driver";

fn provision(name: &str) -> Provision {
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
    Provision::new(d.join("tools"), Some(shipped), manifest).on("linux", "x86_64")
}

/// A desktop that is there until `ended`: from then on this connection to it never works again.
struct Desk {
    inner: FakeScreen,
    ended: Arc<AtomicBool>,
}

impl Desk {
    fn there(&self) -> Result<()> {
        if self.ended.load(Ordering::SeqCst) {
            return Err(Error::Gone("the connection is closed".to_owned()));
        }
        Ok(())
    }
}

impl Backend for Desk {
    fn status(&self) -> BoxFuture<'_, Status> {
        // the driver does not notice
        Box::pin(async { Status::Ready })
    }
    fn shot(&self) -> BoxFuture<'_, Result<Shot>> {
        Box::pin(async move {
            self.there()?;
            self.inner.shot().await
        })
    }
    fn front(&self) -> BoxFuture<'_, Result<App>> {
        Box::pin(async move {
            self.there()?;
            self.inner.front().await
        })
    }
    fn act(&self, act: Act) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            self.there()?;
            self.inner.act(act).await
        })
    }
}

fn key() -> Act {
    Act::Key {
        combo: "a".to_owned(),
    }
}

// INV-live-4
#[tokio::test]
async fn a_desktop_that_was_started_again_is_opened_again_whatever_found_it_gone() {
    for by in ["live", "act", "act_by_person", "shot", "front"] {
        let ends: Arc<Mutex<Vec<Arc<AtomicBool>>>> = Arc::default();
        let made = ends.clone();
        let open: Opener = Arc::new(move |_| {
            let ended = Arc::new(AtomicBool::new(false));
            made.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(ended.clone());
            Ok(Arc::new(Desk {
                inner: FakeScreen::demo(),
                ended,
            }) as Arc<dyn Backend>)
        });
        let screen = Prepared::new(provision(&format!("again-{by}")), Some(open), || true);
        let opened = || ends.lock().unwrap_or_else(PoisonError::into_inner).len();
        assert!(screen.live().await.is_ok());
        assert_eq!(opened(), 1);
        for e in ends.lock().unwrap_or_else(PoisonError::into_inner).iter() {
            e.store(true, Ordering::SeqCst);
        }
        let gone = match by {
            "live" => screen.live().await.is_err(),
            "act" => screen.act(key()).await.is_err(),
            "act_by_person" => screen.act_by_person(key()).await.is_err(),
            "shot" => screen.shot().await.is_err(),
            _ => screen.front().await.is_err(),
        };
        assert!(gone, "{by}");
        assert_eq!(screen.revive().await, Status::Ready, "{by}");
        assert!(screen.live().await.is_ok(), "{by}");
        assert_eq!(opened(), 2, "{by}");
    }
}

// INV-live-4
#[tokio::test]
async fn a_desktop_that_starts_after_anybot_did_is_found_when_somebody_looks() {
    let there = Arc::new(AtomicBool::new(false));
    let now = there.clone();
    let open: Opener = Arc::new(|_| Ok(Arc::new(FakeScreen::demo()) as Arc<dyn Backend>));
    let screen = Prepared::new(provision("later"), Some(open), move || {
        now.load(Ordering::SeqCst)
    })
    .with_retry_cooldown(Duration::ZERO);
    assert!(matches!(screen.revive().await, Status::NotReady(n) if n.code == "no_desktop"));
    there.store(true, Ordering::SeqCst);
    assert_eq!(screen.revive().await, Status::Ready);
}

// INV-live-4
#[tokio::test]
async fn somebody_looking_never_makes_the_desktop_ask_the_person_again() {
    for (code, tries) in [
        ("portal_declined", 1),
        ("portal_no_answer", 1),
        ("no_desktop", 4),
    ] {
        let asked = Arc::new(AtomicUsize::new(0));
        let n = asked.clone();
        let open: Opener = Arc::new(move |_| {
            n.fetch_add(1, Ordering::SeqCst);
            Err(NotReady::new(code))
        });
        let screen =
            Prepared::new(provision(code), Some(open), || true).with_retry_cooldown(Duration::ZERO);
        assert!(matches!(screen.status().await, Status::NotReady(_)));
        for _ in 0..3 {
            assert!(matches!(screen.revive().await, Status::NotReady(n) if n.code == code));
        }
        assert_eq!(asked.load(Ordering::SeqCst), tries, "{code}");
        // the person's own Retry does ask
        let _ = screen.recheck().await;
        assert_eq!(asked.load(Ordering::SeqCst), tries + 1, "{code}");
    }
}

struct Looks(Mutex<Vec<Result<Frame>>>, AtomicUsize);

impl Shoot for Looks {
    fn name(&self) -> &'static str {
        "looks"
    }
    fn shoot(&self) -> Result<Frame> {
        let mut v = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if v.is_empty() {
            return Err(Error::Failed("no more".to_owned()));
        }
        v.remove(0)
    }
    fn wake(&self) {
        self.1.fetch_add(1, Ordering::SeqCst);
    }
}

fn native(d: &Path, looks: Arc<Looks>) -> Native {
    let exe = d.join("cua-driver");
    assert!(std::fs::create_dir_all(d).is_ok());
    assert!(std::fs::hard_link(env!("CARGO_BIN_EXE_fake_cua_driver"), &exe).is_ok());
    Native::new(Cua::new(exe), None, d.join("shots")).with_shooter(Some(looks))
}

#[tokio::test]
async fn a_desktop_that_ended_or_sleeps_is_said_and_the_drivers_old_picture_is_not_shown_for_it() {
    let d = anybot_store::scratch::path("screen-tests", "gone-native");
    let looks = Arc::new(Looks(
        Mutex::new(vec![
            Err(Error::Gone("closed".to_owned())),
            Err(Error::NotReady(NotReady::new("screen_asleep"))),
        ]),
        AtomicUsize::new(0),
    ));
    let n = native(&d, looks.clone());
    // the first look learns the size from the driver
    assert!(n.live().await.is_ok());
    assert!(matches!(n.live().await, Err(Error::Gone(_))));
    assert!(matches!(n.live().await, Err(Error::NotReady(n)) if n.code == "screen_asleep"));
    // a pointer passing over leaves a sleeping screen alone, a key wakes it
    let _ = n.act_by_person(Act::Move { at: (1, 1) }).await;
    assert_eq!(looks.1.load(Ordering::SeqCst), 0);
    let _ = n.act_by_person(key()).await;
    assert_eq!(looks.1.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_resolution_that_changes_is_asked_for_again_so_presses_land_right() {
    let d = anybot_store::scratch::path("screen-tests", "resized");
    let looks = Arc::new(Looks(
        Mutex::new(vec![
            Ok(Frame::new(1280, 800, [1, 2, 3, 255])),
            Ok(Frame::new(1280, 800, [1, 2, 3, 255])),
            Ok(Frame::new(640, 400, [1, 2, 3, 255])),
            Ok(Frame::new(640, 400, [1, 2, 3, 255])),
        ]),
        AtomicUsize::new(0),
    ));
    let n = native(&d, looks);
    let asked = || {
        std::fs::read_to_string(d.join("cua-driver.log"))
            .unwrap_or_default()
            .matches("get_desktop_state")
            .count()
    };
    assert!(n.live().await.is_ok());
    let first = asked();
    assert!(n.live().await.is_ok() && n.live().await.is_ok());
    assert_eq!(asked(), first);
    assert!(n.live().await.is_ok());
    assert_eq!(asked(), first + 1);
    assert!(n.live().await.is_ok());
    assert_eq!(asked(), first + 1);
}
