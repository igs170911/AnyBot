//! Keeping the video of a viewer who takes it over a reliable line (a WebSocket) from falling behind: such a line
//! never loses a picture, it only delivers them later and later, so pictures are left out instead.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// A line that has not taken a picture after this long is behind.
const LATE: Duration = Duration::from_millis(700);
/// The most pictures on their way at once.
const ON_THE_WAY: usize = 40;

/// What to do with one picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Send,
    /// Leave it out.
    Skip,
    /// Leave it out, and ask for a picture the viewer can start from.
    SkipAndAsk,
}

/// The pictures on their way to one viewer.
#[derive(Default)]
pub struct Pace {
    sent: VecDeque<Instant>,
    /// The viewer can take a picture that builds on the one before.
    follows: bool,
}

impl Pace {
    /// Whether the picture that came at `now` is sent.
    pub fn next(&mut self, key: bool, now: Instant) -> Turn {
        let late = self
            .sent
            .front()
            .is_some_and(|at| now.saturating_duration_since(*at) > LATE);
        if late || self.sent.len() >= ON_THE_WAY {
            self.follows = false;
            return Turn::Skip;
        }
        if !key && !self.follows {
            return Turn::SkipAndAsk;
        }
        self.follows = true;
        self.sent.push_back(now);
        Turn::Send
    }

    /// The viewer took one picture at `now`; how long that one was on its way.
    pub fn taken(&mut self, now: Instant) -> Option<Duration> {
        let at = self.sent.pop_front()?;
        Some(now.saturating_duration_since(at))
    }

    /// Pictures were lost before they came here: the next one sent must be one to start from.
    pub fn lost(&mut self) {
        self.follows = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_line_that_falls_behind_is_given_nothing_until_it_caught_up_and_then_a_key() {
        let t = Instant::now();
        let mut p = Pace::default();
        assert_eq!(
            p.next(false, t),
            Turn::SkipAndAsk,
            "a viewer starts from a key"
        );
        assert_eq!(p.next(true, t), Turn::Send);
        assert_eq!(p.next(false, t), Turn::Send);
        let later = t + LATE + Duration::from_millis(1);
        assert_eq!(p.next(false, later), Turn::Skip);
        assert_eq!(p.next(true, later), Turn::Skip, "a key would be late too");
        assert_eq!(p.taken(later), Some(LATE + Duration::from_millis(1)));
        p.taken(later);
        assert_eq!(p.taken(later), None);
        assert_eq!(p.next(false, later), Turn::SkipAndAsk);
        assert_eq!(p.next(true, later), Turn::Send);
        p.lost();
        assert_eq!(p.next(false, later), Turn::SkipAndAsk);
    }

    proptest! {
        // INV-live-3
        #[test]
        fn what_is_sent_can_always_be_played_and_never_piles_up(
            steps in proptest::collection::vec((0u8..4, any::<bool>(), 0u64..300), 1..300)
        ) {
            let (mut p, mut now) = (Pace::default(), Instant::now());
            // whether the last picture made was sent, and what is on its way
            let (mut unbroken, mut way) = (false, VecDeque::new());
            for (what, key, ms) in steps {
                now += Duration::from_millis(ms);
                match what {
                    0 => { p.taken(now); way.pop_front(); }
                    1 => { p.lost(); unbroken = false; }
                    _ => {
                        let sent = p.next(key, now) == Turn::Send;
                        if sent {
                            prop_assert!(key || unbroken, "a picture that builds on one never sent");
                            prop_assert!(way.front().is_none_or(|at| now - *at <= LATE));
                            way.push_back(now);
                        }
                        unbroken = sent;
                        prop_assert!(way.len() <= ON_THE_WAY);
                    }
                }
            }
        }
    }
}
