//! Shared types and helpers for the 60-question M4 presentation evaluation suite.

use anybot_core::presentation::{PresentationInput, PresentationMode};

/// Evaluation split to prevent overfitting to prompts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Split {
    Tuning,
    Holdout,
}

impl Split {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Tuning => "tuning",
            Self::Holdout => "holdout",
        }
    }
}

/// One natural-language presentation benchmark question.
#[derive(Debug, Clone, Copy)]
pub struct EvalCase {
    pub id: &'static str,
    pub category: &'static str,
    pub split: Split,
    pub prompt: &'static str,
    pub input: PresentationInput,
}

const fn base_input() -> PresentationInput {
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

pub const fn plain() -> PresentationInput {
    base_input()
}

pub const fn text_pref() -> PresentationInput {
    PresentationInput {
        explicit_text: true,
        ..base_input()
    }
}

pub const fn comparison(rows: usize) -> PresentationInput {
    PresentationInput {
        has_structured_data: true,
        row_count: rows,
        is_comparison: true,
        ..base_input()
    }
}

pub const fn timeseries(rows: usize) -> PresentationInput {
    PresentationInput {
        has_structured_data: true,
        row_count: rows,
        is_time_series: true,
        ..base_input()
    }
}

pub const fn calculator() -> PresentationInput {
    PresentationInput {
        has_formula: true,
        ..base_input()
    }
}

pub const fn workflow() -> PresentationInput {
    PresentationInput {
        is_workflow: true,
        ..base_input()
    }
}

pub const fn c(
    id: &'static str,
    category: &'static str,
    split: Split,
    prompt: &'static str,
    input: PresentationInput,
) -> EvalCase {
    EvalCase {
        id,
        category,
        split,
        prompt,
        input,
    }
}

/// All 11 required categories from the master plan (U-3.1).
pub const CATEGORIES: [&str; 11] = [
    "simple_qa",
    "comparison",
    "timeseries",
    "calculator",
    "decision",
    "workflow",
    "execution_result",
    "report",
    "knowledge",
    "missing_data",
    "text_preference",
];
