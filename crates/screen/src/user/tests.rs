use proptest::prelude::*;

use super::*;

const T: Duration = Duration::from_millis(1500);

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

proptest! {
    // INV-screen-6
    #[test]
    fn nothing_is_sent_within_the_quiet_time_of_the_persons_last_input(
        touches in proptest::collection::vec(0u64..5000, 1..20),
        look in 0u64..9000,
    ) {
        let base = Instant::now();
        let a = Activity::new();
        for t in &touches {
            a.touch_at(at(base, *t));
        }
        let last = *touches.iter().max().unwrap_or(&0);
        let rest = a.remaining(at(base, look));
        // free to send exactly when the quiet time has passed since the last touch
        prop_assert_eq!(rest.is_zero(), look >= last + 1500);
        if look >= last {
            prop_assert_eq!(rest, T.saturating_sub(Duration::from_millis(look - last)));
        }
    }

    // INV-screen-6
    #[test]
    fn a_device_of_xtest_is_never_a_person_whatever_surrounds_the_name(
        pre in "[ -~]{0,12}", post in "[ -~]{0,12}", upper in any::<bool>(),
    ) {
        let word = if upper { "XTEST" } else { "xtest" };
        let name = format!("{pre}{word}{post}");
        prop_assert!(is_synthetic(&name));
    }

    // INV-screen-6
    #[test]
    fn a_name_without_xtest_is_a_person(name in "[ -~]{0,30}") {
        prop_assume!(!name.to_ascii_lowercase().contains("xtest"));
        prop_assert!(!is_synthetic(&name));
    }

    // INV-screen-6
    #[test]
    fn a_time_older_than_the_known_last_touch_changes_nothing(a_ms in 0u64..5000, b_ms in 0u64..5000) {
        let base = Instant::now();
        let x = Activity::new();
        let y = Activity::new();
        x.touch_at(at(base, a_ms));
        x.touch_at(at(base, b_ms));
        y.touch_at(at(base, a_ms.max(b_ms)));
        prop_assert_eq!(x.remaining(at(base, 6000)), y.remaining(at(base, 6000)));
        prop_assert_eq!(x.touched_since(at(base, 2500)), y.touched_since(at(base, 2500)));
    }
}

#[test]
fn the_real_devices_of_a_vnc_desktop_are_people_and_the_test_ones_are_not() {
    assert!(is_synthetic("Virtual core XTEST pointer"));
    assert!(is_synthetic("Virtual core XTEST keyboard"));
    assert!(!is_synthetic("TigerVNC pointer"));
    assert!(!is_synthetic("Logitech USB Receiver"));
}

#[tokio::test]
async fn a_desktop_nobody_touched_is_free_at_once() {
    let a = Activity::with(Duration::from_millis(80), Duration::from_millis(400));
    assert_eq!(a.settle().await, Settle::Free);
}

#[tokio::test]
async fn a_person_who_stops_is_waited_for_and_then_it_goes_on() {
    let quiet = Duration::from_millis(80);
    let a = Activity::with(quiet, Duration::from_millis(2000));
    let began = Instant::now();
    a.touch();
    let got = a.settle().await;
    assert!(
        matches!(got, Settle::Waited(w) if w >= Duration::from_millis(60)),
        "{got:?}"
    );
    assert!(began.elapsed() >= quiet);
    assert!(a.remaining(Instant::now()).is_zero());
}

// INV-screen-6
#[tokio::test]
async fn a_person_who_never_stops_is_waited_for_only_the_longest_wait() {
    let a = std::sync::Arc::new(Activity::with(
        Duration::from_millis(100),
        Duration::from_millis(300),
    ));
    a.touch();
    let busy = a.clone();
    let hand = tokio::spawn(async move {
        for _ in 0..40 {
            busy.touch();
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    });
    let began = Instant::now();
    assert_eq!(a.settle().await, Settle::Busy);
    assert!(
        began.elapsed() < Duration::from_millis(900),
        "{:?}",
        began.elapsed()
    );
    hand.abort();
}

#[test]
fn input_after_a_moment_is_told_and_before_it_is_not() {
    let base = Instant::now();
    let a = Activity::new();
    a.touch_at(at(base, 100));
    assert!(a.touched_since(at(base, 50)));
    assert!(!a.touched_since(at(base, 100)));
    assert!(!a.touched_since(at(base, 200)));
}
