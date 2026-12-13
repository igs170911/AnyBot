//! Property tests for the task resource budget ledger (INV-budget-1).

use proptest::prelude::*;

use super::{BudgetLedger, CallKind, ResourceBudget};

proptest! {
    // INV-budget-1
    #[test]
    fn reserve_and_reconcile_match_exact_actuals_and_never_exceed_call_caps(
        main_cap in 1u32..10,
        aux_cap in 1u32..10,
        ops in prop::collection::vec((any::<bool>(), 0u64..500, 0u64..500, 0u64..500, 0u64..500), 1..30),
    ) {
        let limit = ResourceBudget {
            main_calls: Some(main_cap),
            aux_calls: Some(aux_cap),
            total_input: Some(50_000),
            total_output: Some(50_000),
            wall_ms: Some(10_000),
        };
        let mut ledger = BudgetLedger::new(limit);
        let mut sum_in = 0u64;
        let mut sum_out = 0u64;
        let mut main_n = 0u32;
        let mut aux_n = 0u32;

        for (is_main, est_in, est_out, act_in, act_out) in ops {
            let kind = if is_main { CallKind::Main } else { CallKind::Aux };
            if let Ok(r) = ledger.reserve(kind, est_in, est_out, 0) {
                ledger.reconcile(r, act_in, act_out);
                sum_in += act_in;
                sum_out += act_out;
                if is_main { main_n += 1; } else { aux_n += 1; }
            }
        }

        let u = ledger.used();
        prop_assert!(u.main_calls <= main_cap);
        prop_assert!(u.aux_calls <= aux_cap);
        prop_assert_eq!(u.main_calls, main_n);
        prop_assert_eq!(u.aux_calls, aux_n);
        prop_assert_eq!(u.total_input, sum_in);
        prop_assert_eq!(u.total_output, sum_out);
    }
}
