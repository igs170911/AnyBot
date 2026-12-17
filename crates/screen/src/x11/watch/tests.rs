use std::time::{Duration, Instant};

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
