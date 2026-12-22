//! The wheel and the drag: actions of many small steps, between which the person is looked for (INV-screen-7).

use std::thread::sleep;
use std::time::Instant;

use super::{BUTTON_PRESS, BUTTON_RELEASE, DRAG_REST, KEY_PRESS, KEY_RELEASE, STEP, X11};
use crate::backend::Result;
use crate::input::{NOTCH, Turn};
use crate::native::lock;

/// The most notches one turn of the person's wheel makes: a flick of a touchpad is not a minute of scrolling.
const MOST: i32 = 30;

/// The whole notches in `by` and what was `left` of the turns before; a turn the other way starts afresh.
fn notches(left: &mut i32, by: i32) -> i32 {
    if left.signum() * by.signum() < 0 {
        *left = 0;
    }
    let all = left.saturating_add(by);
    *left = all % NOTCH;
    (all / NOTCH).clamp(-MOST, MOST)
}

impl X11 {
    /// Do `what` with the modifier keys `mods` held around it.
    pub(super) fn with_mods(&self, mods: u32, what: impl FnOnce() -> Result<()>) -> Result<()> {
        let held = if mods == 0 {
            Vec::new()
        } else {
            self.modifier_keys(mods)?
        };
        for k in &held {
            self.fake(KEY_PRESS, *k, 0, 0)?;
        }
        let done = what();
        for k in held.iter().rev() {
            self.fake(KEY_RELEASE, *k, 0, 0)?;
        }
        done
    }

    /// Turn the wheel as the person does (the caller holds the input lock): X11 knows only notches, so what is less
    /// than one is kept for the next turn. All at once: the person's own hand sets the pace.
    pub(super) fn wheel_by_person(&self, at: (i32, i32), turn: Turn, mods: u32) -> Result<()> {
        let (across, down) = {
            let mut left = lock(&self.turned);
            (notches(&mut left.0, turn.dx), notches(&mut left.1, turn.dy))
        };
        self.move_to(at)?;
        self.with_mods(mods, || {
            for (n, back, on) in [(down, 4, 5), (across, 6, 7)] {
                for _ in 0..n.abs() {
                    let b = if n < 0 { back } else { on };
                    self.fake(BUTTON_PRESS, b, 0, 0)?;
                    self.fake(BUTTON_RELEASE, b, 0, 0)?;
                }
            }
            Ok(())
        })?;
        self.sync()
    }

    /// Turn the wheel `notches` times with button `b` (the caller holds the input lock), stopping when a person moves in.
    pub(super) fn wheel(&self, at: (i32, i32), b: u8, notches: u32) -> Result<()> {
        let began = Instant::now();
        self.move_to(at)?;
        for i in 0..notches {
            if i > 0 {
                sleep(STEP);
                self.stop_for_person(began, i as usize, notches as usize)?;
            }
            self.fake(BUTTON_PRESS, b, 0, 0)?;
            self.fake(BUTTON_RELEASE, b, 0, 0)?;
            self.sync()?;
        }
        Ok(())
    }

    /// Press at `from`, move to `to`, let go (the caller holds the input lock). A person moving in lets the button go
    /// where the pointer is, so none is left held.
    pub(super) fn drag_between(&self, from: (i32, i32), to: (i32, i32)) -> Result<()> {
        let began = Instant::now();
        self.move_to(from)?;
        self.sync()?;
        self.fake(BUTTON_PRESS, 1, 0, 0)?;
        self.sync()?;
        sleep(DRAG_REST);
        let mut stopped = Ok(());
        for i in 1..=16 {
            stopped = self.stop_for_person(began, i as usize - 1, 16);
            if stopped.is_err() {
                break;
            }
            self.move_to((
                from.0 + (to.0 - from.0) * i / 16,
                from.1 + (to.1 - from.1) * i / 16,
            ))?;
            self.sync()?;
            sleep(STEP.saturating_mul(2));
        }
        if stopped.is_ok() {
            sleep(DRAG_REST);
        }
        self.fake(BUTTON_RELEASE, 1, 0, 0)?;
        self.sync()?;
        stopped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    proptest::proptest! {
        // FR-scr-15: a touchpad tells many small turns: together they go as far as one big one, never a notch each
        #[test]
        fn small_turns_one_way_add_up_to_their_sum(turns in proptest::collection::vec(1i32..400, 0..60), up: bool) {
            let way = if up { -1 } else { 1 };
            let mut left = 0;
            let made: i32 = turns.iter().map(|t| notches(&mut left, t * way)).sum();
            proptest::prop_assert_eq!(made, turns.iter().sum::<i32>() / NOTCH * way);
        }

        #[test]
        fn a_turn_the_other_way_counts_from_nothing(left in -99i32..100, by in -3000i32..3000) {
            let mut kept = left;
            let made = notches(&mut kept, by);
            let from = if left.signum() * by.signum() < 0 { 0 } else { left };
            proptest::prop_assert_eq!(made * NOTCH + kept, from + by);
        }
    }
}
