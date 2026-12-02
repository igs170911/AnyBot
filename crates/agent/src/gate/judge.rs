//! Judging a whole call (FR-gate-1, 5, 8–11): the mode, the actions it
//! contains and the rules, with no database and no waiting.

use anybot_core::Mode;
use anybot_store::GateRule;
use serde_json::Value;

use super::extract::{Action, Where, extract};
use super::matcher::{Base, Judged, Outcome, judge};

/// Why a call came out as it did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// 「allow all」: nothing is looked at.
    AllowAll,
    /// A rule decided (the id is in [`Judgement::rule`]).
    Rule,
    /// No rule fits, so it is asked.
    NoRule,
    /// The command cannot be followed.
    Unreadable,
    /// 「ask about everything」.
    AskAll,
    /// Something went wrong while judging, so it is asked.
    Error,
    /// The user already refused this very call in this turn.
    Refused,
    /// This machine has no sandbox, so a command is asked (FR-gate-19).
    NoSandbox,
}

impl Why {
    /// A code the web translates.
    pub fn code(self) -> &'static str {
        match self {
            Self::AllowAll => "allow_all",
            Self::Rule => "rule",
            Self::NoRule => "no_rule",
            Self::Unreadable => "unreadable",
            Self::AskAll => "ask_all",
            Self::Error => "error",
            Self::Refused => "refused",
            Self::NoSandbox => "no_sandbox",
        }
    }
}

/// The gate's answer about one call, with everything it was built from.
#[derive(Debug, Clone)]
pub struct Judgement {
    /// The Bot's mode.
    pub mode: Mode,
    /// Allow, ask or block.
    pub outcome: Outcome,
    /// Why.
    pub why: Why,
    /// The rule that decided: the one that blocks, or the one that asks.
    pub rule: Option<i64>,
    /// Each action and what the rules said about it.
    pub results: Vec<(Action, Judged)>,
    /// The machine.
    pub machine: String,
    /// Why the command cannot be followed, if it cannot.
    pub unreadable: Option<&'static str>,
}

impl Judgement {
    /// Something broke while judging: ask (NFR-gate-4).
    pub fn broken(mode: Mode) -> Self {
        Self {
            mode,
            outcome: Outcome::Ask,
            why: Why::Error,
            rule: None,
            results: Vec::new(),
            machine: "host".into(),
            unreadable: None,
        }
    }

    /// The ids of the rules that matched any action.
    pub fn rule_ids(&self) -> Vec<i64> {
        self.results.iter().filter_map(|(_, j)| j.rule).collect()
    }
}

/// What is judged: one tool call.
pub struct Call<'a> {
    /// The tool's name.
    pub tool: &'a str,
    /// Its category switch, if any.
    pub category: Option<&'a str>,
    /// Its arguments.
    pub args: &'a Value,
}

/// Judge `call` for a Bot in `mode` with `rules`.
pub fn judge_call(
    mode: Mode,
    rules: &[GateRule],
    call: &Call<'_>,
    at: &Where<'_>,
    base: &Base<'_>,
) -> Judgement {
    let ex = extract(call.tool, call.category, call.args, at);
    let mut j = Judgement {
        mode,
        outcome: Outcome::Allow,
        why: Why::Rule,
        rule: None,
        results: Vec::new(),
        machine: ex.machine.clone(),
        unreadable: ex.unreadable,
    };
    if mode == Mode::AllowAll {
        j.why = Why::AllowAll;
        return j;
    }
    j.results = ex
        .actions
        .into_iter()
        .map(|a| {
            let v = judge(rules, &a, &ex.machine, base);
            (a, v)
        })
        .collect();
    let first = |o: Outcome| {
        j.results
            .iter()
            .find(|(_, v)| v.outcome == o)
            .map(|(_, v)| v.rule)
    };
    if let Some(rule) = first(Outcome::Block) {
        (j.outcome, j.rule) = (Outcome::Block, rule);
    } else if j.unreadable.is_some() {
        (j.outcome, j.why) = (Outcome::Ask, Why::Unreadable);
    } else if mode == Mode::AskAll {
        (j.outcome, j.why) = (Outcome::Ask, Why::AskAll);
    } else if let Some(rule) = first(Outcome::Ask) {
        j.outcome = Outcome::Ask;
        (j.why, j.rule) = (
            if rule.is_some() {
                Why::Rule
            } else {
                Why::NoRule
            },
            rule,
        );
    }
    j
}

#[cfg(test)]
mod tests;
