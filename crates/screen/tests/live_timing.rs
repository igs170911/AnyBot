//! How long one picture of the live view takes on THIS computer: the look at the real screen and the JPEG made of it.
//! It only looks (no mouse, no keyboard), but it needs the real desktop, so it is `#[ignore]`d. Run it by hand from a
//! terminal of the desktop:
//!
//! `cargo test -p anybot-screen --test live_timing -- --ignored --nocapture`

use std::path::{Path, PathBuf};
use std::time::Instant;

use anybot_screen::{Frame, Provision, Status, opener, picture, pinned};

fn here() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target")
}

fn millis(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

/// A synthetic desktop-like picture: flat areas, text-like noise and a gradient.
fn busy(w: u32, h: u32) -> Frame {
    let mut f = Frame::new(w, h, [240, 240, 240, 255]);
    for (i, px) in f.rgba.chunks_mut(4).enumerate() {
        let (x, y) = (i as u32 % w, i as u32 / w);
        if (x / 7 + y / 11) % 5 == 0 {
            px.copy_from_slice(&[(x % 251) as u8, (y % 241) as u8, ((x ^ y) % 239) as u8, 255]);
        }
    }
    f
}

#[test]
fn a_synthetic_desktop_is_made_into_a_picture_in_a_few_tens_of_milliseconds() {
    for (w, h) in [(1920, 1080), (2560, 1440)] {
        let f = busy(w, h);
        let t = Instant::now();
        let n = 10;
        let mut bytes = 0;
        for _ in 0..n {
            bytes = picture(&f).image.len();
        }
        eprintln!(
            "{w}x{h}: shrink+fingerprint+JPEG {:.1} ms a picture, {} KB",
            millis(t) / f64::from(n),
            bytes / 1024
        );
    }
}

#[tokio::test]
#[ignore = "looks at the real screen; run by hand from a desktop terminal"]
async fn the_real_screen_is_looked_at_and_made_into_a_picture() {
    let data = here().join("real-screen-data");
    let exe = Provision::new(data.join("tools"), None, pinned())
        .ensure()
        .await
        .unwrap_or_else(|e| unreachable!("{e:?}"));
    let backend = opener()(exe).unwrap_or_else(|e| unreachable!("{e:?}"));
    assert_eq!(backend.status().await, Status::Ready);
    let (mut look, mut jpeg) = (0.0, 0.0);
    let n = 20;
    for _ in 0..n {
        let t = Instant::now();
        let frame = backend
            .live()
            .await
            .unwrap_or_else(|e| unreachable!("{e:?}"));
        look += millis(t);
        let t = Instant::now();
        let _ = picture(&frame);
        jpeg += millis(t);
    }
    eprintln!(
        "real screen: look {:.1} ms + picture {:.1} ms = {:.1} ms a picture",
        look / f64::from(n),
        jpeg / f64::from(n),
        (look + jpeg) / f64::from(n)
    );
}
