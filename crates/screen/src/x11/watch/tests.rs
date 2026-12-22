use std::sync::Arc;
use std::time::{Duration, Instant};

use x11rb::protocol::xproto::ConnectionExt as _;

use super::*;
use crate::input::Input;

fn devices() -> HashMap<u16, String> {
    [
        (4, "Virtual core XTEST pointer"),
        (5, "Virtual core XTEST keyboard"),
        (6, "TigerVNC pointer"),
        (7, "TigerVNC keyboard"),
    ]
    .into_iter()
    .map(|(i, n)| (i, n.to_owned()))
    .collect()
}

// INV-screen-6
#[test]
fn only_the_xtest_devices_are_the_bots_own_hand() {
    let known = devices();
    assert!(!is_person(&known, 4));
    assert!(!is_person(&known, 5));
    assert!(is_person(&known, 6));
    assert!(is_person(&known, 7));
    // a device that appeared later and is not known yet is a person's
    assert!(is_person(&known, 42));
}

/// What the real desktop says of the Bot's own input: sent through the same XTest hand the Bot uses, it must not be
/// told to the watcher as a person's (measured by hand with `xinput test-xi2 --root` and `xdotool`: the events come from
/// the slave devices "Virtual core XTEST pointer" and "Virtual core XTEST keyboard", never the VNC or evdev ones).
// INV-screen-6
#[test]
#[ignore = "moves the real pointer a little and presses Shift on the real desktop; make real-desktop"]
fn real_desktop_own_input_is_not_taken_for_a_person() {
    let x = super::super::probe().expect("a real X11 desktop to try on");
    let a = x
        .user_activity()
        .expect("XInput2 raw events on this desktop");
    // let the watcher start and anything already in flight (the person's own last move) settle
    std::thread::sleep(Duration::from_millis(1700));
    let at = x.cursor().expect("the pointer");
    let from = Instant::now();
    for _ in 0..5 {
        x.pointer((at.0 + 1, at.1), None, 0).expect("move");
        x.pointer(at, None, 0).expect("move back");
        x.key(0, 0xffe1).expect("shift");
        x.scroll(at, 1).expect("wheel");
        x.scroll(at, -1).expect("wheel back");
    }
    std::thread::sleep(Duration::from_millis(400));
    assert!(
        !a.touched_since(from),
        "the Bot's own input was taken for a person's"
    );
}

/// A throwaway X server of its own (not the person's desktop), ended by its process number when dropped.
pub(in crate::x11) struct Xvfb(std::process::Child);

impl Drop for Xvfb {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub(in crate::x11) fn own_server(n: u32) -> (Xvfb, X11) {
    let name = format!(":{n}");
    let child = std::process::Command::new("Xvfb")
        .args([
            &name,
            "-screen",
            "0",
            "640x480x24",
            "-ac",
            "-nolisten",
            "tcp",
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("Xvfb is installed");
    let guard = Xvfb(child);
    for _ in 0..100 {
        if let Some(x) = super::super::probe_display(Some(&name)) {
            return (guard, x);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("Xvfb {name} did not start");
}

/// Someone (a person, as far as the Bot can tell) uses the mouse `after` from now.
fn person_in(a: &Arc<Activity>, after: Duration) {
    let a = a.clone();
    std::thread::spawn(move || {
        std::thread::sleep(after);
        a.touch();
    });
}

fn stopped_at(r: &crate::backend::Result<()>) -> usize {
    match r {
        Err(Error::NotReady(n)) if n.code == "user_took_over" => {
            usize::try_from(n.params["done"].as_u64().unwrap_or(u64::MAX)).unwrap_or(usize::MAX)
        }
        other => panic!("not stopped for a person: {other:?}"),
    }
}

// INV-screen-7
#[test]
#[ignore = "starts its own Xvfb; make check-all"]
fn real_xvfb_typing_stops_at_the_next_key_when_a_person_moves_in() {
    let (_server, mut x) = own_server(96);
    let a = Arc::new(Activity::new());
    x.user = Some(a.clone());
    let began = Instant::now();
    person_in(&a, Duration::from_millis(150));
    let r = x.type_text(&"a".repeat(400));
    let done = stopped_at(&r);
    assert!((1..400).contains(&done), "stopped after {done} of 400");
    assert!(began.elapsed() < Duration::from_millis(2500));
    // with nobody there the same text is typed to the end
    x.user = Some(Arc::new(Activity::new()));
    assert!(x.type_text(&"a".repeat(20)).is_ok());
}

// INV-screen-7
#[test]
#[ignore = "starts its own Xvfb; make check-all"]
fn real_xvfb_a_drag_that_a_person_interrupts_lets_the_button_go() {
    let (_server, mut x) = own_server(95);
    let a = Arc::new(Activity::new());
    x.user = Some(a.clone());
    person_in(&a, Duration::from_millis(300));
    let r = x.drag((10, 10), (600, 400));
    stopped_at(&r);
    let state = x
        .conn
        .query_pointer(x.root)
        .expect("ask")
        .reply()
        .expect("answer");
    assert!(
        u16::from(state.mask) & 0x100 == 0,
        "button 1 is still held: {:?}",
        state.mask
    );
}

// INV-screen-7
#[test]
#[ignore = "starts its own Xvfb; make check-all"]
fn real_xvfb_the_wheel_stops_between_notches_when_a_person_moves_in() {
    let (_server, mut x) = own_server(94);
    let a = Arc::new(Activity::new());
    x.user = Some(a.clone());
    person_in(&a, Duration::from_millis(100));
    let r = x.scroll((50, 50), 600);
    let done = stopped_at(&r);
    assert!((1..600).contains(&done), "stopped after {done} of 600");
}
