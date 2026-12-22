//! How many bits and pictures a second the video has, and stepping between them by how the line of a viewer copes: a
//! slow line is given a smaller video instead of a late one.

use std::time::{Duration, Instant};

/// One step of the video.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rate {
    pub kbps: u32,
    /// The widest picture sent; a bigger screen is shrunk to this.
    pub width: usize,
    /// The most pictures a second.
    pub fps: u32,
}

const fn rate(kbps: u32, width: usize, fps: u32) -> Rate {
    Rate { kbps, width, fps }
}

/// From the best down. A desktop with text takes one or two megabits whatever the step; the rest is for what changes
/// all of it at once (another window, a film), which a smaller step would leave pictures out for.
pub const RATES: [Rate; 6] = [
    rate(30_000, 1920, 60),
    rate(12_000, 1920, 60),
    rate(6_000, 1920, 60),
    rate(2_500, 1600, 30),
    rate(1_200, 1280, 30),
    rate(500, 960, 15),
];
/// The step a viewer starts at.
pub const START: usize = 1;

/// A line that holds a picture this much longer than its quickest one is filling up.
const SLOWER: Duration = Duration::from_millis(200);
/// This much is too long on any line (one that was slow from the start has no quick time to compare with).
const TOO_LONG: Duration = Duration::from_millis(500);
/// The quickest time of a line grows by a second in this many.
const FORGET: u32 = 200;
/// More packets lost than this is a line given too much.
const LOST: f32 = 0.08;
/// A line this bad is given far too much: it goes down two steps at once.
const FAR_TOO_LONG: Duration = Duration::from_millis(1000);
const MOST_LOST: f32 = 0.25;
/// After a step (or a picture to start from, which is big) the line has this long to settle.
const SETTLE: Duration = Duration::from_millis(1500);
/// The same for one that is far too bad still: the person sees nothing move meanwhile.
const SETTLE_FAR: Duration = Duration::from_millis(700);
/// A line that coped this long is tried one step up; the wait doubles each time that was too much.
const PATIENCE: Duration = Duration::from_secs(6);
const MOST_PATIENCE: Duration = Duration::from_secs(300);

/// How the line of one viewer copes.
pub struct Line {
    step: usize,
    /// The quickest there and back, and when it was last heard of; it is forgotten slowly, for a line that became a
    /// farther one.
    quickest: Option<(Duration, Instant)>,
    /// When the step last changed.
    moved: Instant,
    /// When a big picture was last sent.
    big: Instant,
    /// When the line last had trouble.
    trouble: Instant,
    patience: Duration,
    rose: bool,
}

impl Line {
    pub fn new(now: Instant) -> Self {
        Self {
            step: START,
            quickest: None,
            moved: now,
            big: now,
            trouble: now,
            patience: PATIENCE,
            rose: false,
        }
    }

    /// The step of [`RATES`] this line is given.
    pub fn step(&self) -> usize {
        self.step
    }

    /// A picture to start from goes out: it is big, so what comes after it is late once.
    pub fn sent_key(&mut self, now: Instant) {
        self.big = now;
    }

    /// The line took `delay` there and back, and lost `lost` of its packets (0 to 1).
    pub fn heard(&mut self, delay: Duration, lost: f32, now: Instant) {
        let quickest = self.quickest.map_or(delay, |(q, at)| {
            delay.min(q + now.saturating_duration_since(at) / FORGET)
        });
        self.quickest = Some((quickest, now));
        if lost > MOST_LOST || delay > FAR_TOO_LONG {
            self.down(2, SETTLE_FAR, now);
        } else if lost > LOST || delay > (quickest + SLOWER).min(TOO_LONG) {
            self.down(1, SETTLE, now);
        } else if self.step > 0
            && now.saturating_duration_since(self.trouble.max(self.moved)) >= self.patience
        {
            self.step -= 1;
            self.moved = now;
            self.rose = true;
        }
    }

    /// The line could not take what it was given.
    pub fn behind(&mut self, now: Instant) {
        self.down(1, SETTLE, now);
    }

    fn down(&mut self, by: usize, settle: Duration, now: Instant) {
        self.trouble = now;
        if self.step + 1 < RATES.len()
            && now.saturating_duration_since(self.moved.max(self.big)) >= settle
        {
            self.step = (self.step + by).min(RATES.len() - 1);
            self.moved = now;
            if std::mem::take(&mut self.rose) {
                self.patience = (self.patience * 2).min(MOST_PATIENCE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Hear of a line every 100 ms for `secs` seconds: slow when given more than `can` kilobits a second.
    fn live(line: &mut Line, now: &mut Instant, secs: u64, can: u32) -> Vec<usize> {
        let mut steps = vec![line.step()];
        for _ in 0..secs * 10 {
            *now += Duration::from_millis(100);
            let slow = RATES[line.step()].kbps > can;
            line.heard(
                Duration::from_millis(if slow { 900 } else { 20 }),
                0.0,
                *now,
            );
            if steps.last() != Some(&line.step()) {
                steps.push(line.step());
            }
        }
        steps
    }

    #[test]
    fn a_good_line_gets_the_best_and_a_slow_one_what_it_can_take() {
        let mut now = Instant::now();
        let mut line = Line::new(now);
        assert_eq!(live(&mut line, &mut now, 10, 50_000), [1, 0]);
        // it got slow (the person walked away from the access point): down, a step at a time
        let steps = live(&mut line, &mut now, 5, 1_300);
        assert_eq!(steps, [0, 1, 2, 3, 4]);
    }

    #[test]
    fn a_line_that_cannot_take_more_is_tried_less_and_less_often() {
        let mut now = Instant::now();
        let mut line = Line::new(now);
        let tries = |s: Vec<usize>| s.windows(2).filter(|w| w[1] < w[0]).count();
        let first = tries(live(&mut line, &mut now, 120, 3_000));
        let later = tries(live(&mut line, &mut now, 120, 3_000));
        assert!(first > later && later <= 1, "{first} tries, then {later}");
        assert_eq!(line.step(), 3);
    }

    #[test]
    fn a_far_line_is_not_a_slow_one_and_lost_packets_are_trouble() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let mut line = Line::new(t);
        for i in 1..50 {
            line.heard(Duration::from_millis(280), 0.0, at(i * 100));
        }
        assert_eq!(line.step(), START);
        line.heard(Duration::from_millis(280), 0.1, at(5_000));
        assert_eq!(line.step(), START + 1);
        // a big picture is late once, and that is no trouble
        line.sent_key(at(9_000));
        line.heard(Duration::from_millis(900), 0.0, at(9_400));
        assert_eq!(line.step(), START + 1);
        // so much lost that one step down would not do
        line.heard(Duration::from_millis(280), 0.6, at(11_000));
        assert_eq!(line.step(), START + 3);
    }

    #[test]
    fn a_picture_to_start_from_every_few_seconds_does_not_keep_the_line_down() {
        let mut now = Instant::now();
        let mut line = Line::new(now);
        for _ in 0..5 {
            line.sent_key(now);
            live(&mut line, &mut now, 2, 50_000);
        }
        assert_eq!(line.step(), 0);
    }

    proptest! {
        // INV-live-8
        #[test]
        fn the_step_is_always_one_of_the_rates_goes_up_by_one_and_settles_in_between(
            heard in proptest::collection::vec((0u64..2_000, 0f32..1.0, 0u64..4_000, 0u8..8), 1..200)
        ) {
            let mut now = Instant::now();
            let mut line = Line::new(now);
            for (delay, lost, later, what) in heard {
                now += Duration::from_millis(later);
                let (before, moved) = (line.step(), line.moved);
                match what {
                    0 => line.sent_key(now),
                    1 => line.behind(now),
                    _ => line.heard(Duration::from_millis(delay), lost * lost, now),
                }
                prop_assert!(line.step() < RATES.len() && line.step() <= before + 2 && before <= line.step() + 1);
                prop_assert!(line.step() == before || now - moved >= SETTLE_FAR, "it moved before the line settled");
            }
        }
    }
}
