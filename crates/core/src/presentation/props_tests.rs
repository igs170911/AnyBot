//! Property tests for deterministic presentation policy (INV-ui-1).

use proptest::prelude::*;

use super::{PresentationInput, PresentationMode, SuggestedKind, decide};

fn any_mode() -> impl Strategy<Value = PresentationMode> {
    prop_oneof![
        Just(PresentationMode::Rich),
        Just(PresentationMode::Auto),
        Just(PresentationMode::Text),
    ]
}

proptest! {
    // INV-ui-1
    #[test]
    fn hard_rules_always_fallback_to_plain_text(
        mode in any_mode(),
        explicit_text in any::<bool>(),
        explicit_ui in any::<bool>(),
        client_supports_ui in any::<bool>(),
        has_structured_data in any::<bool>(),
        row_count in 0usize..20,
        is_time_series in any::<bool>(),
        has_formula in any::<bool>(),
        is_comparison in any::<bool>(),
        is_workflow in any::<bool>(),
    ) {
        let d = decide(PresentationInput {
            mode,
            explicit_text,
            explicit_ui,
            client_supports_ui,
            has_structured_data,
            row_count,
            is_time_series,
            has_formula,
            is_comparison,
            is_workflow,
        });
        if !client_supports_ui || explicit_text || (mode == PresentationMode::Text && !explicit_ui) {
            prop_assert!(!d.eligible);
            prop_assert_eq!(d.kind, SuggestedKind::Text);
        }
        if !has_structured_data {
            prop_assert_ne!(d.kind, SuggestedKind::Chart);
            prop_assert_ne!(d.kind, SuggestedKind::DataTable);
        }
    }
}
