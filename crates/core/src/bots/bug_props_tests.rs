//! Property tests for the fixed Bot-name limit bugs (#689).

use super::{NAME_MAX, check_bot_text};

/// What FR-bot-14 says (user decision 12-02): a name has 1 to 60 characters.
const SPEC_MAX: usize = 60;
use crate::{Lang, text};
use proptest::prelude::*;

proptest! {
    // bug: 7c7f30b2
    #[test]
    fn a_name_is_valid_exactly_when_it_has_one_to_sixty_characters(
        ch in prop_oneof![Just('a'), Just('名'), Just('😀')],
        n in 0usize..(SPEC_MAX + 20),
        pad in "[ ]{0,3}",
    ) {
        let name = format!("{pad}{}{pad}", ch.to_string().repeat(n));
        let ok = check_bot_text(&name, "", "").is_ok();
        prop_assert_eq!(ok, (1..=SPEC_MAX).contains(&n));
    }

    // bug: 7c7f30b2
    #[test]
    fn the_message_for_a_bad_name_states_the_limit_the_check_uses(lang in prop_oneof![Just(Lang::ZhTw), Just(Lang::En)]) {
        let said = text(lang, "err.bot_name_length");
        prop_assert!(said.contains(&SPEC_MAX.to_string()) && NAME_MAX == SPEC_MAX, "{said}");
    }
}
