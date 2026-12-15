//! Task-level resource budget and ledger (T-3): reserve before a model call,
//! reconcile after, so main and auxiliary calls share one ceiling.

/// Whether a model call is on the main loop or an auxiliary branch
/// (summary, verifier, title, vision, curation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallKind {
    /// Main turn model call.
    Main,
    /// Auxiliary model call.
    Aux,
}

/// Limits for one task. `None` means no cap on that dimension.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResourceBudget {
    /// Maximum main model calls.
    pub main_calls: Option<u32>,
    /// Maximum auxiliary model calls.
    pub aux_calls: Option<u32>,
    /// Maximum total input tokens (uncached + cache read + cache write).
    pub total_input: Option<u64>,
    /// Maximum total output tokens.
    pub total_output: Option<u64>,
    /// Maximum wall-clock time in milliseconds.
    pub wall_ms: Option<u64>,
}

impl ResourceBudget {
    /// Tiered default for a simple Q&A turn.
    #[must_use]
    pub const fn simple() -> Self {
        Self {
            main_calls: Some(4),
            aux_calls: Some(4),
            total_input: Some(200_000),
            total_output: Some(16_000),
            wall_ms: Some(120_000),
        }
    }

    /// Tiered default for a normal tool-using task.
    #[must_use]
    pub const fn tool_task() -> Self {
        Self {
            main_calls: Some(40),
            aux_calls: Some(20),
            total_input: Some(2_000_000),
            total_output: Some(120_000),
            wall_ms: Some(600_000),
        }
    }

    /// Tiered default for a `/goal` task.
    #[must_use]
    pub const fn goal() -> Self {
        Self {
            main_calls: Some(120),
            aux_calls: Some(60),
            total_input: Some(8_000_000),
            total_output: Some(400_000),
            wall_ms: Some(1_800_000),
        }
    }
}

/// Cumulative usage recorded by a [`BudgetLedger`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BudgetUsed {
    /// Main model calls reserved/completed.
    pub main_calls: u32,
    /// Auxiliary model calls reserved/completed.
    pub aux_calls: u32,
    /// Input tokens reserved/completed.
    pub total_input: u64,
    /// Output tokens reserved/completed.
    pub total_output: u64,
}

/// Which dimension of a [`ResourceBudget`] was exceeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetExhausted {
    /// Main model call limit reached.
    MainCalls,
    /// Auxiliary model call limit reached.
    AuxCalls,
    /// Total input token limit reached.
    TotalInput,
    /// Total output token limit reached.
    TotalOutput,
    /// Wall-clock time limit reached.
    WallTime,
}

/// A reservation held while one model call is in flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reservation {
    est_input: u64,
    est_output: u64,
}

/// Single-owner accounting ledger for one task.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BudgetLedger {
    limit: ResourceBudget,
    used: BudgetUsed,
}

impl BudgetLedger {
    /// Start a new ledger with `limit` and zero usage.
    #[must_use]
    pub const fn new(limit: ResourceBudget) -> Self {
        Self {
            limit,
            used: BudgetUsed {
                main_calls: 0,
                aux_calls: 0,
                total_input: 0,
                total_output: 0,
            },
        }
    }

    /// Restore a ledger from persisted usage (crash/resume does not reset spent budget).
    #[must_use]
    pub const fn restore(limit: ResourceBudget, used: BudgetUsed) -> Self {
        Self { limit, used }
    }

    /// Current cumulative usage (including in-flight reservations).
    #[must_use]
    pub const fn used(&self) -> BudgetUsed {
        self.used
    }

    /// Check limits and atomically reserve capacity for one call.
    pub fn reserve(
        &mut self,
        kind: CallKind,
        est_input: u64,
        est_output: u64,
        elapsed_ms: u64,
    ) -> Result<Reservation, BudgetExhausted> {
        if let Some(max) = self.limit.wall_ms
            && elapsed_ms >= max
        {
            return Err(BudgetExhausted::WallTime);
        }
        match kind {
            CallKind::Main => {
                if let Some(max) = self.limit.main_calls
                    && self.used.main_calls >= max
                {
                    return Err(BudgetExhausted::MainCalls);
                }
            }
            CallKind::Aux => {
                if let Some(max) = self.limit.aux_calls
                    && self.used.aux_calls >= max
                {
                    return Err(BudgetExhausted::AuxCalls);
                }
            }
        }
        let next_in = self.used.total_input.saturating_add(est_input);
        if let Some(max) = self.limit.total_input
            && next_in > max
        {
            return Err(BudgetExhausted::TotalInput);
        }
        let next_out = self.used.total_output.saturating_add(est_output);
        if let Some(max) = self.limit.total_output
            && next_out > max
        {
            return Err(BudgetExhausted::TotalOutput);
        }
        match kind {
            CallKind::Main => self.used.main_calls = self.used.main_calls.saturating_add(1),
            CallKind::Aux => self.used.aux_calls = self.used.aux_calls.saturating_add(1),
        }
        self.used.total_input = next_in;
        self.used.total_output = next_out;
        Ok(Reservation {
            est_input,
            est_output,
        })
    }

    /// Replace an in-flight reservation's estimates with the actual reported tokens.
    pub fn reconcile(&mut self, r: Reservation, actual_input: u64, actual_output: u64) {
        self.used.total_input = self
            .used
            .total_input
            .saturating_sub(r.est_input)
            .saturating_add(actual_input);
        self.used.total_output = self
            .used
            .total_output
            .saturating_sub(r.est_output)
            .saturating_add(actual_output);
    }
}

#[cfg(test)]
mod props_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserve_enforces_call_token_and_wall_limits() {
        let mut b = BudgetLedger::new(ResourceBudget {
            main_calls: Some(1),
            aux_calls: Some(1),
            total_input: Some(100),
            total_output: Some(50),
            wall_ms: Some(1_000),
        });
        assert_eq!(
            b.reserve(CallKind::Main, 10, 10, 1_000),
            Err(BudgetExhausted::WallTime)
        );
        let r = b.reserve(CallKind::Main, 60, 20, 100).unwrap();
        assert_eq!(
            b.reserve(CallKind::Main, 10, 10, 200),
            Err(BudgetExhausted::MainCalls)
        );
        assert_eq!(
            b.reserve(CallKind::Aux, 50, 10, 200),
            Err(BudgetExhausted::TotalInput)
        );
        b.reconcile(r, 40, 15);
        let r2 = b.reserve(CallKind::Aux, 50, 10, 200).unwrap();
        b.reconcile(r2, 30, 5);
        assert_eq!(
            b.used(),
            BudgetUsed {
                main_calls: 1,
                aux_calls: 1,
                total_input: 70,
                total_output: 20,
            }
        );
    }

    #[test]
    fn restore_preserves_spent_budget_across_restart() {
        let limit = ResourceBudget::simple();
        let mut b = BudgetLedger::restore(
            limit,
            BudgetUsed {
                main_calls: 4,
                aux_calls: 0,
                total_input: 10_000,
                total_output: 500,
            },
        );
        assert_eq!(
            b.reserve(CallKind::Main, 100, 10, 0),
            Err(BudgetExhausted::MainCalls)
        );
    }

    #[test]
    fn tiers_grow_from_simple_to_goal_and_output_limit_is_enforced() {
        let (s, t, g) = (
            ResourceBudget::simple(),
            ResourceBudget::tool_task(),
            ResourceBudget::goal(),
        );
        assert!(s.main_calls < t.main_calls && t.main_calls < g.main_calls);
        assert!(s.aux_calls < t.aux_calls && t.aux_calls < g.aux_calls);
        assert!(s.total_input < t.total_input && t.total_input < g.total_input);
        assert!(s.total_output < t.total_output && t.total_output < g.total_output);
        assert!(s.wall_ms < t.wall_ms && t.wall_ms < g.wall_ms);

        let mut b = BudgetLedger::new(ResourceBudget {
            main_calls: None,
            aux_calls: None,
            total_input: None,
            total_output: Some(50),
            wall_ms: None,
        });
        assert_eq!(
            b.reserve(CallKind::Main, 10, 51, 0),
            Err(BudgetExhausted::TotalOutput)
        );
        assert_eq!(b.used(), BudgetUsed::default());
        assert!(b.reserve(CallKind::Main, 10, 50, 0).is_ok());
    }
}
