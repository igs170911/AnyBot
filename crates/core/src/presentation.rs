//! Deterministic presentation policy (M4 U-3): decides whether a turn's
//! answer should stay plain text or use a visual/interactive component,
//! without an extra model call.

/// User presentation preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentationMode {
    /// Proactively use the simplest useful UI when it adds clear value (default).
    Rich,
    /// Conservative: use UI only for explicit requests or strong structured data.
    Auto,
    /// Text-first, while still honoring an explicit UI request in the current turn.
    Text,
}

/// Suggested presentation component kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestedKind {
    /// Plain text / markdown.
    Text,
    /// Structured comparison table (3+ rows).
    DataTable,
    /// Time series or quantitative chart.
    Chart,
    /// Local pure-function interactive calculator.
    Calculator,
    /// Flowchart / architecture / dependency diagram.
    Diagram,
}

impl SuggestedKind {
    /// Short wire name for events.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::DataTable => "data_table",
            Self::Chart => "chart",
            Self::Calculator => "calculator",
            Self::Diagram => "diagram",
        }
    }
}

impl PresentationMode {
    /// Short wire name for events.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Rich => "rich",
            Self::Auto => "auto",
            Self::Text => "text",
        }
    }
}

/// Inputs to [`decide`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentationInput {
    /// Long-term user mode.
    pub mode: PresentationMode,
    /// Current turn explicitly asks for plain text.
    pub explicit_text: bool,
    /// Current turn explicitly asks for a visual/interactive UI.
    pub explicit_ui: bool,
    /// Whether the connected client can render rich UI.
    pub client_supports_ui: bool,
    /// Whether verified structured data from tools/context is available.
    pub has_structured_data: bool,
    /// Number of comparable rows in structured data.
    pub row_count: usize,
    /// Structured data is a time series or numeric distribution.
    pub is_time_series: bool,
    /// Answer involves a parameterized formula / what-if calculation.
    pub has_formula: bool,
    /// Answer compares 3+ items across shared fields.
    pub is_comparison: bool,
    /// Answer describes a workflow, architecture, or dependency graph.
    pub is_workflow: bool,
}

/// Output of [`decide`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentationDecision {
    /// Whether a non-text UI component is eligible.
    pub eligible: bool,
    /// Recommended component kind.
    pub kind: SuggestedKind,
    /// Machine-readable reason code for observability events.
    pub reason_code: &'static str,
}

/// Deterministically decide presentation kind (M4 U-3, INV-ui-1).
#[must_use]
pub const fn decide(input: PresentationInput) -> PresentationDecision {
    if !input.client_supports_ui {
        return PresentationDecision {
            eligible: false,
            kind: SuggestedKind::Text,
            reason_code: "no_client_ui",
        };
    }
    if input.explicit_text {
        return PresentationDecision {
            eligible: false,
            kind: SuggestedKind::Text,
            reason_code: "explicit_text",
        };
    }
    if matches!(input.mode, PresentationMode::Text) && !input.explicit_ui {
        return PresentationDecision {
            eligible: false,
            kind: SuggestedKind::Text,
            reason_code: "text_mode",
        };
    }
    if input.has_structured_data && input.is_time_series && input.row_count >= 2 {
        return PresentationDecision {
            eligible: true,
            kind: SuggestedKind::Chart,
            reason_code: "time_series",
        };
    }
    if input.has_structured_data && input.is_comparison && input.row_count >= 3 {
        return PresentationDecision {
            eligible: true,
            kind: SuggestedKind::DataTable,
            reason_code: "comparison_table",
        };
    }
    if input.has_formula {
        return PresentationDecision {
            eligible: true,
            kind: SuggestedKind::Calculator,
            reason_code: "formula_calculator",
        };
    }
    if input.is_workflow && (matches!(input.mode, PresentationMode::Rich) || input.explicit_ui) {
        return PresentationDecision {
            eligible: true,
            kind: SuggestedKind::Diagram,
            reason_code: "workflow_diagram",
        };
    }
    PresentationDecision {
        eligible: false,
        kind: SuggestedKind::Text,
        reason_code: "plain_sufficient",
    }
}

#[cfg(test)]
mod props_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> PresentationInput {
        PresentationInput {
            mode: PresentationMode::Rich,
            explicit_text: false,
            explicit_ui: false,
            client_supports_ui: true,
            has_structured_data: false,
            row_count: 0,
            is_time_series: false,
            has_formula: false,
            is_comparison: false,
            is_workflow: false,
        }
    }

    #[test]
    fn selects_chart_table_calculator_diagram_or_plain_text() {
        assert_eq!(decide(base()).kind, SuggestedKind::Text);
        assert_eq!(
            decide(PresentationInput {
                has_structured_data: true,
                is_time_series: true,
                row_count: 5,
                ..base()
            })
            .kind,
            SuggestedKind::Chart
        );
        assert_eq!(
            decide(PresentationInput {
                has_structured_data: true,
                is_comparison: true,
                row_count: 3,
                ..base()
            })
            .kind,
            SuggestedKind::DataTable
        );
        assert_eq!(
            decide(PresentationInput {
                has_formula: true,
                ..base()
            })
            .kind,
            SuggestedKind::Calculator
        );
        assert_eq!(
            decide(PresentationInput {
                is_workflow: true,
                ..base()
            })
            .kind,
            SuggestedKind::Diagram
        );
    }

    #[test]
    fn wire_names_are_stable() {
        let kinds = [
            (SuggestedKind::Text, "text"),
            (SuggestedKind::DataTable, "data_table"),
            (SuggestedKind::Chart, "chart"),
            (SuggestedKind::Calculator, "calculator"),
            (SuggestedKind::Diagram, "diagram"),
        ];
        for (k, n) in kinds {
            assert_eq!(k.as_str(), n);
        }
        let modes = [
            (PresentationMode::Rich, "rich"),
            (PresentationMode::Auto, "auto"),
            (PresentationMode::Text, "text"),
        ];
        for (m, n) in modes {
            assert_eq!(m.as_str(), n);
        }
    }
}
