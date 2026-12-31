//! The connection to the desktop's accessibility bus (Linux), which tells the elements of windows: found when it is
//! first needed, and looked for again when it is not there.

#[cfg(target_os = "linux")]
use std::time::{Duration, Instant};

use crate::native::Native;

/// The connection to the desktop's accessibility bus, made the first time a field is read.
#[derive(Default)]
pub(crate) struct A11y {
    /// When it was last looked for; `None`: it is to be looked for now.
    #[cfg(target_os = "linux")]
    pub(in crate::native) tried: Option<Instant>,
    #[cfg(target_os = "linux")]
    bus: Option<zbus::Connection>,
}

/// One that was not there is looked for again after this long: it comes back when the person logs in again.
#[cfg(target_os = "linux")]
const LOOK_AGAIN: Duration = Duration::from_secs(10);

#[cfg(target_os = "linux")]
impl A11y {
    fn is_due(&self) -> bool {
        self.tried
            .is_none_or(|t| self.bus.is_none() && t.elapsed() >= LOOK_AGAIN)
    }
}

impl Native {
    /// The accessibility bus of the desktop, found and switched on the first time it is asked for: a program started while
    /// the tree is off publishes none, so this is asked before the first look and the first action, not only when a
    /// window already shows a field (then nothing ever switched it on, 12-12).
    #[cfg(target_os = "linux")]
    pub(crate) async fn accessibility_bus(&self) -> Option<zbus::Connection> {
        if !self.fields {
            return None;
        }
        let mut a11y = self.a11y.lock().await;
        if a11y.is_due() {
            a11y.tried = Some(Instant::now());
            let session = self.cua.env_value("DBUS_SESSION_BUS_ADDRESS");
            // programs already open publish theirs once started again
            crate::atspi::switch_on(session.as_deref()).await;
            let given = self.cua.env_value("AT_SPI_BUS_ADDRESS");
            a11y.bus = crate::atspi::bus(given.as_deref(), session.as_deref()).await;
        }
        a11y.bus.clone()
    }

    /// Whether the accessibility bus was asked for and is not there.
    #[cfg(target_os = "linux")]
    pub(in crate::native) async fn accessibility_missing(&self) -> bool {
        let a11y = self.a11y.lock().await;
        a11y.tried.is_some() && a11y.bus.is_none()
    }

    /// Switch the desktop's accessibility tree on before a look or an action (Linux; elsewhere the driver needs nothing).
    #[cfg(target_os = "linux")]
    pub(crate) async fn ready_accessibility(&self) {
        let _ = self.accessibility_bus().await;
    }

    /// Elsewhere the driver reads everything itself.
    #[cfg(not(target_os = "linux"))]
    pub(in crate::native) fn accessibility_missing(&self) -> std::future::Ready<bool> {
        std::future::ready(false)
    }
}

#[cfg(test)]
mod tests {
    // 12-30: the service came back and nothing looked for it until AnyBot was started again
    #[cfg(target_os = "linux")]
    #[test]
    fn a_bus_that_was_not_there_is_looked_for_again_after_a_while() {
        use super::*;
        let mut a11y = A11y::default();
        assert!(a11y.is_due());
        a11y.tried = Some(Instant::now());
        assert!(!a11y.is_due());
        a11y.tried = Instant::now().checked_sub(LOOK_AGAIN);
        assert!(a11y.is_due());
    }
}
