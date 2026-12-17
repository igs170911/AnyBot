//! The phases add up to the whole, inner phases take their time from the outer one, and each action starts at zero.

use super::*;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn of(t: &Timing, name: &str) -> Duration {
    t.parts()
        .iter()
        .find(|p| p.0 == name)
        .map_or(Duration::ZERO, |p| p.1)
}

#[test]
fn the_phases_add_up_to_the_total_and_an_inner_one_is_not_counted_twice() {
    let c = Arc::new(Clock::default());
    c.begin();
    {
        let _look = c.lap(Phase::Look);
        std::thread::sleep(ms(30));
        {
            let _gate = c.lap(Phase::Gate);
            std::thread::sleep(ms(20));
        }
    }
    std::thread::sleep(ms(10));
    c.end();
    let t = c.last().unwrap();
    let sum: Duration = t.parts().iter().map(|p| p.1).sum();
    assert_eq!(sum, t.total);
    assert!(of(&t, "look") >= ms(30) && of(&t, "look") < ms(48), "{t:?}");
    assert!(of(&t, "gate") >= ms(20) && of(&t, "gate") < ms(38), "{t:?}");
    assert!(of(&t, "other") >= ms(10), "{t:?}");
}

#[test]
fn a_new_action_starts_from_zero() {
    let c = Arc::new(Clock::default());
    c.begin();
    drop(c.lap(Phase::Send));
    std::thread::sleep(ms(15));
    c.end();
    c.begin();
    c.end();
    let t = c.last().unwrap();
    assert!(t.total < ms(10), "{t:?}");
    assert!(t.parts().iter().all(|p| p.1 < ms(10)), "{t:?}");
}

#[test]
fn the_reads_of_an_action_are_counted() {
    let c = Arc::new(Clock::default());
    c.begin();
    for _ in 0..3 {
        drop(c.lap(Phase::Read));
    }
    drop(c.lap(Phase::Send));
    c.end();
    assert_eq!(c.last().unwrap().reads(), 3);
    c.begin();
    c.end();
    assert_eq!(c.last().unwrap().reads(), 0);
}
