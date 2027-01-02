//! The desktop's end of the clipboard, as GNOME's portal serves it.

use std::os::fd::OwnedFd;

use zbus::object_server::SignalEmitter;
use zbus::zvariant::{Fd, ObjectPath, OwnedObjectPath, OwnedValue};

use super::*;
use crate::portal::peer;

const AT: &str = "/org/freedesktop/portal/desktop";
const SESSION: &str = "/org/freedesktop/portal/desktop/session/1/a";

#[derive(Default)]
struct Desk {
    reads: Arc<Mutex<Option<std::io::PipeReader>>>,
    done: Arc<Mutex<Vec<(u32, bool)>>>,
}

#[zbus::interface(name = "org.freedesktop.portal.Clipboard")]
impl Desk {
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        1
    }
    fn selection_write(&self, _session: OwnedObjectPath, _serial: u32) -> Fd<'static> {
        let (r, w) = std::io::pipe().unwrap();
        *self.reads.lock().unwrap() = Some(r);
        Fd::from(OwnedFd::from(w))
    }
    fn selection_write_done(&self, _session: OwnedObjectPath, serial: u32, success: bool) {
        self.done.lock().unwrap().push((serial, success));
    }
    #[zbus(signal)]
    async fn selection_transfer(
        to: &SignalEmitter<'_>,
        session: ObjectPath<'_>,
        mime: &str,
        serial: u32,
    ) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn selection_owner_changed(
        to: &SignalEmitter<'_>,
        session: ObjectPath<'_>,
        now: std::collections::HashMap<&str, OwnedValue>,
    ) -> zbus::Result<()>;
}

async fn until(what: impl Fn() -> bool) {
    for _ in 0..200 {
        if what() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("it did not come to that");
}

#[tokio::test]
async fn whoever_pastes_gets_our_text_until_another_program_copies_something() {
    let pair = peer::pair().await;
    let desk = Desk::default();
    let (reads, done) = (desk.reads.clone(), desk.done.clone());
    pair.served.object_server().at(AT, desk).await.unwrap();
    let ours = Arc::new(Mutex::new(Some("你好🙂".to_owned())));
    let taken = Arc::new(AtomicU64::new(0));
    tokio::spawn(give(pair.asks.clone(), ours.clone(), taken.clone()));
    tokio::spawn(watch(pair.asks.clone(), ours.clone()));
    tokio::time::sleep(Duration::from_millis(100)).await;
    let to = SignalEmitter::new(&pair.served, AT).unwrap();
    let session = || ObjectPath::try_from(SESSION).unwrap();
    Desk::selection_transfer(&to, session(), TEXT[0], 7)
        .await
        .unwrap();
    until(|| !done.lock().unwrap().is_empty()).await;
    assert_eq!(*done.lock().unwrap(), [(7, true)]);
    assert_eq!(taken.load(Ordering::Acquire), 1);
    let mut got = String::new();
    let mut from = reads.lock().unwrap().take().unwrap();
    from.read_to_string(&mut got).unwrap();
    assert_eq!(got, "你好🙂");
    let now = |own: bool| [("session_is_owner", OwnedValue::from(own))].into();
    Desk::selection_owner_changed(&to, session(), now(true))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(ours.lock().unwrap().is_some(), "that was ours");
    Desk::selection_owner_changed(&to, session(), now(false))
        .await
        .unwrap();
    until(|| ours.lock().unwrap().is_none()).await;
}

#[tokio::test]
async fn a_failed_write_does_not_leave_stale_text_in_the_cache() {
    let ours = Mutex::new(None);
    let err = put(&ours, "never-copied".to_owned(), async {
        Err(failed("portal refused"))
    })
    .await;
    assert!(err.is_err());
    assert_eq!(ours.lock().unwrap().as_deref(), None);

    let ok = put(&ours, "copied".to_owned(), async { Ok(()) }).await;
    assert!(ok.is_ok());
    assert_eq!(ours.lock().unwrap().as_deref(), Some("copied"));
}
