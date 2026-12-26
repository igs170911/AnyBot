//! Judging a whole call (FR-gate-1, 5, 8–11): the mode, the actions it
//! contains and the rules, with no database and no waiting.

use anybot_core::Mode;
use anybot_core::risk::{Risk, RiskInput, classify};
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
    /// It touches a protected place: AnyBot's own data folder (NFR-bot-3), or
    /// writes a shell startup file, `~/.ssh`, `.git/hooks` or an agent's settings that run commands (`.claude/settings.json`, `.mcp.json`…); blocked in every mode.
    OwnData,
    /// The `anybot` tool is about to widen what a Bot may do: asked in every mode.
    Loosen,
    /// No rule is about the command, and it is kept in its project with no network (INV-box-2).
    Boxed,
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
            Self::OwnData => "own_data",
            Self::Loosen => "loosen",
            Self::Boxed => "boxed",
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
    /// The tool will re-judge this call itself with the real target (e.g. screen, browser secret fill).
    pub deferred: bool,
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
            deferred: false,
        }
    }

    /// Deterministic risk tier for this judgement (R-C, INV-risk-2).
    #[must_use]
    pub fn risk(&self) -> Risk {
        let in_scope = self.outcome != Outcome::Block && self.why != Why::OwnData;
        let unknown = matches!(
            self.why,
            Why::Unreadable | Why::Error | Why::NoSandbox | Why::Loosen
        ) || self.results.is_empty()
            || self
                .results
                .iter()
                .any(|(a, _)| matches!(a.category, "mcp" | "command"));
        let side_effect = self.results.iter().any(|(a, _)| {
            !matches!(
                (a.category, a.action),
                ("file" | "anybot", "read") | ("screen", "look") | ("secret", "list")
            )
        });
        let reversible = self.outcome == Outcome::Allow && !unknown;
        classify(RiskInput {
            in_scope,
            side_effect,
            reversible,
            unknown,
        })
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

/// What the rules said, adjusted for the `anybot` tool: reading and changing AnyBot is fine
/// unless a rule says otherwise; widening a Bot always gets a card, only blocking wins.
fn anybot_outcome(a: &Action, mut v: Judged) -> Judged {
    if a.category != "anybot" {
        return v;
    }
    if a.action == "loosen" {
        if v.outcome == Outcome::Allow {
            v.outcome = Outcome::Ask;
        }
    } else if v.rule.is_none() {
        v.outcome = Outcome::Allow;
    }
    v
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
        deferred: ex.deferred,
    };
    let own: Vec<(Action, Judged)> = ex
        .actions
        .iter()
        .filter(|a| super::protect::protected(a, at))
        .map(|a| {
            (
                a.clone(),
                Judged {
                    outcome: Outcome::Block,
                    rule: None,
                },
            )
        })
        .collect();
    if !own.is_empty() {
        (j.outcome, j.why, j.results) = (Outcome::Block, Why::OwnData, own);
        return j;
    }
    let loosens = ex
        .actions
        .iter()
        .any(|a| a.category == "anybot" && a.action == "loosen");
    if mode == Mode::AllowAll && !loosens {
        j.why = Why::AllowAll;
        return j;
    }
    if ex.deferred {
        return j;
    }
    if ex.actions.is_empty() {
        (j.outcome, j.why) = (Outcome::Ask, Why::NoRule);
        return j;
    }
    j.results = ex
        .actions
        .into_iter()
        .map(|a| {
            let v = anybot_outcome(&a, judge(rules, &a, &ex.machine, base));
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
    } else if loosens && first(Outcome::Ask).is_some() {
        (j.outcome, j.why) = (Outcome::Ask, Why::Loosen);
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

/// [`judge_call`] with the rules as they could be read: `None` when they
/// could not (NFR-gate-4). Then the call is asked, never allowed, except in
/// 「allow all」, which looks at no rule; AnyBot's own data stays blocked.
pub fn judge_read(
    mode: Mode,
    rules: Option<&[GateRule]>,
    call: &Call<'_>,
    at: &Where<'_>,
    base: &Base<'_>,
) -> Judgement {
    let j = judge_call(mode, rules.unwrap_or_default(), call, at, base);
    if rules.is_none() && mode != Mode::AllowAll && j.why != Why::OwnData {
        return Judgement::broken(mode);
    }
    j
}

#[cfg(test)]
mod tests;
