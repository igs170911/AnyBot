use std::sync::Arc;
use std::time::{Duration, Instant};

use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    ConnectionExt as _, CreateWindowAux, EventMask, InputFocus, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::*;
use crate::input::{Input, Turn};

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

/// A window over the whole of the server `name` that has the keyboard, on a connection of its own.
fn window_on(name: &str) -> RustConnection {
    let (conn, _) = RustConnection::connect(Some(name)).expect("a second connection");
    let root = conn.setup().roots[0].root;
    let win = conn.generate_id().expect("an id");
    let mask = EventMask::KEY_PRESS | EventMask::KEY_RELEASE | EventMask::BUTTON_PRESS;
    let aux = CreateWindowAux::new().override_redirect(1).event_mask(mask);
    let kind = WindowClass::INPUT_OUTPUT;
    conn.create_window(0, win, root, 0, 0, 640, 480, 0, kind, 0, &aux)
        .expect("a window");
    conn.map_window(win).expect("shown");
    conn.sync().expect("on the server");
    conn.set_input_focus(InputFocus::PARENT, win, 0u32)
        .expect("focus");
    conn.sync().expect("done");
    conn
}

/// What the window was told, short: `+` and `-` a key with its state, `b5` a button with its state.
fn told(conn: &RustConnection) -> Vec<String> {
    std::iter::from_fn(|| conn.poll_for_event().ok().flatten())
        .filter_map(|e| match e {
            Event::KeyPress(k) => Some(format!("+{}", u16::from(k.state))),
            Event::KeyRelease(k) => Some(format!("-{}", u16::from(k.state))),
            Event::ButtonPress(b) => Some(format!("b{} {}", b.detail, u16::from(b.state))),
            _ => None,
        })
        .collect()
}

// INV-live-9, FR-scr-15
#[test]
#[ignore = "starts its own Xvfb; make check-all"]
fn real_xvfb_a_held_key_repeats_until_it_is_let_go_and_the_wheel_turns_both_ways_with_ctrl() {
    let (_server, x) = own_server(97);
    let win = window_on(":97");
    let (left, ctrl) = (0xff51, 0xffe3);
    assert!(x.holds(left) && x.holds(ctrl) && !x.holds(u32::from('a')));
    x.hold(left, true).expect("down");
    std::thread::sleep(Duration::from_millis(1100));
    x.hold(left, false).expect("up");
    std::thread::sleep(Duration::from_millis(100));
    let pressed = told(&win).iter().filter(|e| *e == "+0").count();
    // the server repeats it by itself after 660 ms, 25 times a second
    assert!((5..20).contains(&pressed), "{pressed} presses");
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(told(&win), Vec::<String>::new());

    x.hold(ctrl, true).expect("ctrl down");
    let turn = Turn {
        dx: -100,
        dy: 250,
        fine: false,
    };
    Input::wheel(&x, (50, 50), turn, 0).expect("turned");
    x.hold(ctrl, false).expect("ctrl up");
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(told(&win), ["+0", "b5 4", "b5 4", "b6 4", "-4"]);
}
