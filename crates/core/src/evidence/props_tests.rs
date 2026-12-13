//! Property tests of what counts as the same result (INV-prog-1).

use proptest::prelude::*;

use super::{fingerprint, normalize};

proptest! {
    // INV-prog-1
    #[test]
    fn a_clock_time_and_spacing_never_make_a_result_new(
        words in prop::collection::vec("[a-z]{1,6}", 1..8),
        at in 0usize..8,
        h in 0u32..24,
        m in 0u32..60,
        s in 0u32..60,
    ) {
        let text = words.join(" ");
        let mut with_clock = words;
        let at = at.min(with_clock.len());
        with_clock.insert(at, format!("{h:02}:{m:02}:{s:02}"));
        let spaced = format!("  {}  \n", with_clock.join("\t"));
        prop_assert_eq!(fingerprint(&text), fingerprint(&spaced));
        prop_assert_eq!(normalize(&normalize(&spaced)), normalize(&text));
    }
}
