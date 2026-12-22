//! Seeing the person on an X11 desktop: XInput2 raw events (key, button, motion) on a connection of their own, listening
//! only. Each carries the slave device it came from; what XTest made (our own hand) comes from the "Virtual core XTEST"
//! devices and is not told, everything else is a person (INV-screen-6).

use std::collections::HashMap;
use std::sync::{Arc, Weak};
use std::time::Instant;

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{ConnectionExt as _, EventMask, XIEventMask};
use x11rb::rust_connection::RustConnection;

use serde_json::json;

use super::X11;
use crate::backend::{Error, NotReady, Result};
use crate::user::{Activity, is_synthetic};

/// `XIAllMasterDevices`: raw events are delivered for the master devices, with the slave they came from in `sourceid`.
const ALL_MASTER: u16 = 1;
/// `XIAllDevices`.
const ALL_DEVICES: u16 = 0;

/// The names of the input devices by id.
fn names(conn: &RustConnection) -> HashMap<u16, String> {
    conn.xinput_xi_query_device(ALL_DEVICES)
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|r| {
            r.infos
                .into_iter()
                .map(|d| (d.deviceid, String::from_utf8_lossy(&d.name).into_owned()))
                .collect()
        })
        .unwrap_or_default()
}

/// The device a raw event came from, when it is one of those.
fn source(event: &Event) -> Option<u16> {
    match event {
        Event::XinputRawKeyPress(e) => Some(e.sourceid),
        Event::XinputRawButtonPress(e) | Event::XinputRawMotion(e) => Some(e.sourceid),
        _ => None,
    }
}

/// Whether the device `id` is a person's: every device but the ones XTest makes (one not known is taken for a person's).
fn is_person(known: &HashMap<u16, String>, id: u16) -> bool {
    !known.get(&id).is_some_and(|n| is_synthetic(n))
}

/// Start listening on `conn` (its own connection, to the same desktop), telling `activity` of the person's input.
/// `None` when the server has no XInput2 2.0 or the thread cannot start: the Bot then cannot see the person.
pub(super) fn start(conn: RustConnection, root: u32, activity: &Arc<Activity>) -> Option<()> {
    let version = conn.xinput_xi_query_version(2, 0).ok()?.reply().ok()?;
    if version.major_version < 2 {
        return None;
    }
    let mask = EventMask {
        deviceid: ALL_MASTER,
        mask: vec![
            XIEventMask::RAW_KEY_PRESS | XIEventMask::RAW_BUTTON_PRESS | XIEventMask::RAW_MOTION,
        ],
    };
    conn.xinput_xi_select_events(root, &[mask])
        .ok()?
        .check()
        .ok()?;
    let known = names(&conn);
    let weak = Arc::downgrade(activity);
    std::thread::Builder::new()
        .name("anybot-x11-watch".to_owned())
        .spawn(move || listen(&conn, &weak, known))
        .ok()?;
    Some(())
}

/// Wait for raw events until the connection ends or nobody listens to the answer any more (found out at the next event).
fn listen(conn: &RustConnection, activity: &Weak<Activity>, mut known: HashMap<u16, String>) {
    while let Ok(event) = conn.wait_for_event() {
        let Some(id) = source(&event) else { continue };
        let Some(activity) = activity.upgrade() else {
            return;
        };
        // a device plugged in after the start has no name yet: ask again; one still unknown is taken for a person's
        if !known.contains_key(&id) {
            known = names(conn);
        }
        if is_person(&known, id) {
            activity.touch();
        }
    }
}

impl X11 {
    /// `Err` when a person used the mouse or keyboard since `since`: the action in hand stops where it is, `done` of its
    /// `of` steps made. Not watched (the Bot's own desktop): never.
    pub(super) fn stop_for_person(&self, since: Instant, done: usize, of: usize) -> Result<()> {
        match &self.user {
            Some(a) if a.touched_since(since) => Err(Error::NotReady(NotReady::with(
                "user_took_over",
                json!({"done": done, "of": of}),
            ))),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
pub(super) mod tests;
