//! The quick look at THIS computer's real screen (`wlr_shot.rs` on a wlroots desktop, `x11.rs` on X11, `mac_shot.rs` on a Mac; also
//! `shoot.rs`): how many pictures a second `Backend::live()` gives. It only looks (no mouse, no keyboard), but it needs the
//! real desktop, so it is `#[ignore]`d. Run it by hand from a terminal of the desktop:
//!
//! `cargo test -p anybot-screen --test real_look --release -- --ignored --nocapture`

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anybot_screen::{Provision, Status, opener, pinned};

fn here() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target")
}

#[tokio::test]
#[ignore = "looks at the real screen; run by hand from a desktop terminal"]
async fn the_real_screen_is_looked_at_as_fast_as_it_can_be() {
    let data = here().join("real-screen-data");
    let exe = Provision::new(data.join("tools"), None, pinned())
        .ensure()
        .await
        .unwrap();
    let backend = opener()(exe).unwrap();
    assert_eq!(backend.status().await, Status::Ready);
    // the first look asks the driver (it says how big the screen is), the next ones are the quick look
    let first = backend.live().await.unwrap();
    let (mut n, mut worst) = (0u32, Duration::ZERO);
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        let t = Instant::now();
        let f = backend.live().await.unwrap();
        worst = worst.max(t.elapsed());
        assert_eq!((f.w, f.h), (first.w, first.h));
        n += 1;
    }
    eprintln!(
        "real screen {}x{}: {n} looks in 5 s ({:.1} a second), the slowest {:.0} ms",
        first.w,
        first.h,
        f64::from(n) / 5.0,
        worst.as_secs_f64() * 1000.0
    );
}
