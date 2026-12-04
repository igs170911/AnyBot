//! Taking and freeing the screen of a machine.

use std::time::Duration;

use anybot_tools::Curator;

use super::ScreenHold;

// FR-scr-13
#[test]
fn a_screen_has_one_conversation_at_a_time_and_a_turn_end_frees_it() {
    let hold = ScreenHold::default();
    assert_eq!(hold.claim(1, 10, 100), Ok(()));
    assert_eq!(hold.claim(1, 10, 100), Ok(()));
    assert_eq!(hold.claim(1, 11, 101), Err(10));
    // another machine is another screen
    assert_eq!(hold.claim(2, 11, 101), Ok(()));
    hold.turn_ended(10, 100);
    assert_eq!(hold.claim(1, 11, 101), Ok(()));
    assert_eq!(hold.claim(1, 10, 100), Err(11));
}

// FR-scr-13
#[test]
fn a_quiet_conversation_loses_the_screen_after_the_lease() {
    let hold = ScreenHold::default().with_lease(Duration::ZERO);
    assert_eq!(hold.claim(1, 10, 100), Ok(()));
    assert_eq!(hold.claim(1, 11, 101), Ok(()));
}
