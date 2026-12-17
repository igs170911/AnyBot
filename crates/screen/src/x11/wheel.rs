//! The wheel and the drag: actions of many small steps, between which the person is looked for (INV-screen-7).

use std::thread::sleep;
use std::time::Instant;

use super::{BUTTON_PRESS, BUTTON_RELEASE, DRAG_REST, STEP, X11};
use crate::backend::Result;

impl X11 {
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
