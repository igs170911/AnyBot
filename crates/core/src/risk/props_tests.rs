//! Property tests for deterministic risk classification (INV-risk-1).

use proptest::prelude::*;

use super::{Risk, RiskInput, classify};

proptest! {
    // INV-risk-1
    #[test]
    fn out_of_scope_is_always_r3_and_unknown_or_irreversible_is_never_auto_allowed(
        in_scope in any::<bool>(),
        side_effect in any::<bool>(),
        reversible in any::<bool>(),
        unknown in any::<bool>(),
    ) {
        let r = classify(RiskInput {
            in_scope,
            side_effect,
            reversible,
            unknown,
        });
        if !in_scope {
            prop_assert_eq!(r, Risk::R3);
            prop_assert!(!r.auto_allowed());
        } else if unknown || (side_effect && !reversible) {
            prop_assert_eq!(r, Risk::R2);
            prop_assert!(!r.auto_allowed());
        } else {
            prop_assert!(r.auto_allowed());
        }
    }
}
