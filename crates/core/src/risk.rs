//! Deterministic risk classification (R-C): risk is synthesized from
//! operation, scope, reversibility, side effects, and uncertainty — never
//! from tool name alone.

/// Risk tier for one tool operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Risk {
    /// Authorized read-only within scope.
    R0,
    /// Authorized reversible write within clear scope.
    R1,
    /// External side effect, irreversible, high-cost, or uncertain.
    R2,
    /// Out of scope or forbidden (deny-first).
    R3,
}

/// Inputs that determine an operation's risk tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiskInput {
    /// Whether the target is inside the authorized scope.
    pub in_scope: bool,
    /// Whether the operation has a side effect (mutates local or external state).
    pub side_effect: bool,
    /// Whether a concrete recovery/undo condition exists.
    pub reversible: bool,
    /// Whether the operation's effect or target is unknown/uncertain.
    pub unknown: bool,
}

/// Classify an operation's risk tier deterministically (INV-risk-1).
#[must_use]
pub const fn classify(input: RiskInput) -> Risk {
    if !input.in_scope {
        return Risk::R3;
    }
    if input.unknown {
        return Risk::R2;
    }
    if !input.side_effect {
        return Risk::R0;
    }
    if input.reversible { Risk::R1 } else { Risk::R2 }
}

impl Risk {
    /// Whether this tier may auto-run within an authorized scope and budget.
    #[must_use]
    pub const fn auto_allowed(self) -> bool {
        matches!(self, Self::R0 | Self::R1)
    }

    /// Short wire name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::R0 => "R0",
            Self::R1 => "R1",
            Self::R2 => "R2",
            Self::R3 => "R3",
        }
    }
}

#[cfg(test)]
mod props_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risk_tiers_follow_scope_uncertainty_side_effect_and_reversibility() {
        assert_eq!(
            classify(RiskInput {
                in_scope: true,
                side_effect: false,
                reversible: true,
                unknown: false,
            }),
            Risk::R0
        );
        assert_eq!(
            classify(RiskInput {
                in_scope: true,
                side_effect: true,
                reversible: true,
                unknown: false,
            }),
            Risk::R1
        );
        assert_eq!(
            classify(RiskInput {
                in_scope: true,
                side_effect: true,
                reversible: false,
                unknown: false,
            }),
            Risk::R2
        );
        assert_eq!(
            classify(RiskInput {
                in_scope: true,
                side_effect: false,
                reversible: true,
                unknown: true,
            }),
            Risk::R2
        );
        assert_eq!(
            classify(RiskInput {
                in_scope: false,
                side_effect: false,
                reversible: true,
                unknown: false,
            }),
            Risk::R3
        );
    }
}
