//! The front of the desktop's portal (`xdg-desktop-portal`) started again when it forgot what the desktop can do: when
//! the program behind it (GNOME's or KDE's own) crashes, the front says from then on that nothing can be pressed, also
//! after that program is back, and every new session fails until the front itself is started again (INV-live-4).

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use zbus::Connection;
use zbus::zvariant::OwnedValue;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
/// How long the front may take to be there again, and how often it is asked meanwhile.
const BACK_WITHIN: Duration = Duration::from_secs(10);
const ASK_EVERY: Duration = Duration::from_millis(100);
/// The longest one answer may take: a program that hangs does not hold everything else up.
const ANSWER: Duration = Duration::from_secs(2);
/// Starting it again did not help: not once more before this long, a desktop that really cannot is left alone.
const NOT_AGAIN: Duration = Duration::from_secs(60);

/// When the front was last started again without a session opening since.
#[derive(Default)]
pub(super) struct Mended(Mutex<Option<Instant>>);

impl Mended {
    /// A session opened: the next time the front forgets, it is started again at once.
    pub(super) fn worked(&self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    fn may(&self) -> bool {
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if last.is_some_and(|t| t.elapsed() < NOT_AGAIN) {
            return false;
        }
        *last = Some(Instant::now());
        true
    }
}

/// The kinds of devices the front says can be pressed (a set of bits); `None` when it does not say.
async fn devices(c: &Connection) -> Option<u32> {
    let what = (
        "org.freedesktop.portal.RemoteDesktop",
        "AvailableDeviceTypes",
    );
    let properties = Some("org.freedesktop.DBus.Properties");
    let asked = c.call_method(Some(PORTAL), PORTAL_PATH, properties, "Get", &what);
    let reply = tokio::time::timeout(ANSWER, asked).await.ok()?.ok()?;
    let value: OwnedValue = reply.body().deserialize().ok()?;
    u32::try_from(value).ok()
}

/// Whether the program behind the front is gone. The front still takes what is sent to a session of before and answers
/// that it was done, though nothing is pressed any more: it has to be asked.
pub(super) async fn forgot(c: &Connection) -> bool {
    devices(c).await == Some(0)
}

/// Start the front again when it is there and says nothing can be pressed. True when it can be opened again now.
pub(super) async fn mend(c: &Connection, mended: &Mended) -> bool {
    if !forgot(c).await || !mended.may() {
        return false;
    }
    eprintln!("the desktop's portal lost the program behind it, starting the portal again");
    let asked = c.call_method(
        Some("org.freedesktop.systemd1"),
        "/org/freedesktop/systemd1",
        Some("org.freedesktop.systemd1.Manager"),
        "RestartUnit",
        &("xdg-desktop-portal.service", "replace"),
    );
    match tokio::time::timeout(ANSWER, asked).await {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => {
            eprintln!("the desktop's portal was not started again: {e}");
            return false;
        }
        Err(_) => {
            eprintln!("the desktop's portal was not started again: no answer");
            return false;
        }
    }
    let started = Instant::now();
    while started.elapsed() < BACK_WITHIN {
        if devices(c).await.is_some_and(|d| d != 0) {
            return true;
        }
        tokio::time::sleep(ASK_EVERY).await;
    }
    false
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;
    use crate::portal::peer;

    /// What the front says can be pressed.
    struct Front(Arc<AtomicU32>);

    #[zbus::interface(name = "org.freedesktop.portal.RemoteDesktop")]
    impl Front {
        #[zbus(property)]
        fn available_device_types(&self) -> u32 {
            self.0.load(Ordering::SeqCst)
        }
    }

    /// The program that starts services: the front it starts says `after`.
    struct Services {
        says: Arc<AtomicU32>,
        after: u32,
        asked: Arc<Mutex<Vec<String>>>,
    }

    #[zbus::interface(name = "org.freedesktop.systemd1.Manager")]
    impl Services {
        fn restart_unit(&self, name: &str, mode: &str) -> zbus::zvariant::OwnedObjectPath {
            let mut asked = self.asked.lock().unwrap();
            asked.push(format!("{name} {mode}"));
            self.says.store(self.after, Ordering::SeqCst);
            zbus::zvariant::OwnedObjectPath::try_from("/job/1").unwrap()
        }
    }

    async fn desk(says: u32, after: u32) -> (peer::Pair, Arc<AtomicU32>, Arc<Mutex<Vec<String>>>) {
        let says = Arc::new(AtomicU32::new(says));
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let services = Services {
            says: says.clone(),
            after,
            asked: asked.clone(),
        };
        let pair = peer::pair().await;
        let served = pair.served.object_server();
        served.at(PORTAL_PATH, Front(says.clone())).await.unwrap();
        served
            .at("/org/freedesktop/systemd1", services)
            .await
            .unwrap();
        (pair, says, asked)
    }

    // INV-live-4: what the front of GNOME 50 says after the program behind it crashed (seen on a real one)
    #[tokio::test]
    async fn a_portal_that_forgot_what_can_be_pressed_is_started_again_each_time_it_worked_in_between()
     {
        let (pair, says, asked) = desk(0, 7).await;
        let mended = Mended::default();
        assert!(forgot(&pair.asks).await);
        assert!(mend(&pair.asks, &mended).await);
        assert!(!forgot(&pair.asks).await);
        assert_eq!(
            *asked.lock().unwrap(),
            ["xdg-desktop-portal.service replace"]
        );
        mended.worked();
        says.store(0, Ordering::SeqCst);
        assert!(mend(&pair.asks, &mended).await);
        assert_eq!(asked.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn a_portal_that_works_or_is_not_there_is_left_alone() {
        let (pair, _, asked) = desk(7, 7).await;
        assert!(!mend(&pair.asks, &Mended::default()).await);
        assert!(asked.lock().unwrap().is_empty());
        // nobody ever answers: given up on, not waited for
        let silent = peer::pair().await;
        let mended = Mended::default();
        let gave_up = tokio::time::timeout(ANSWER * 2, mend(&silent.asks, &mended));
        assert_eq!(gave_up.await, Ok(false));
    }

    #[tokio::test]
    async fn one_that_starting_again_does_not_help_is_not_started_over_and_over() {
        let (pair, _, asked) = desk(0, 0).await;
        let mended = Mended::default();
        assert!(mended.may());
        for _ in 0..3 {
            assert!(!mend(&pair.asks, &mended).await);
        }
        assert!(asked.lock().unwrap().is_empty());
    }
}
