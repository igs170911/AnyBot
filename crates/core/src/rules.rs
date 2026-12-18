//! Rules about text (09-2): a rule is a moment, a condition block and what to do. The permission
//! gate's rules are the moment "before the Bot acts"; these are the others. Data, not code.

mod assessment;
mod cond;
mod ledger;
mod shield;
mod stream;
mod verify;
pub(crate) mod words;

pub use assessment::{TaskAssessment, assess_turn};
pub use cond::{CONDITIONS, FIXABLE, wants_simplified};
pub use ledger::{
    CheckRecord, CheckStatus, EffectKind, EffectRecord, EvidenceRef, Ledger, ObservationStatus,
};
pub use stream::Stream;
pub use verify::{OpenChange, Run, open_changes, unverified};
pub use words::{VERIFY_HINT, model_question, model_says_yes, rewrite as rewrite_hint};

/// The moments a rule can run at: the user's message arrives, the Bot is about to act (the
/// permission gate), a tool finished, the answer is about to be sent.
pub const PHASES: &[&str] = &["message", "before", "after", "reply"];

/// What a rule does with a text it finds something in: fix it, send the answer back to be
/// written again, ask the user, or only mark it.
pub const HOWS: &[&str] = &["fix", "retry", "ask", "flag"];

/// How many times the model is asked about the rules of one turn (FR-rule-3).
pub const MAX_MODEL_ASKS: u32 = crate::limits::REPLY_RULE_MAX_MODEL_ASKS;

/// How many times an answer is sent back to be written again (FR-rule-4).
pub const MAX_RETRIES: u32 = crate::limits::REPLY_RULE_MAX_RETRIES;

/// A rule on text, as the engine reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRule {
    /// Its row.
    pub id: i64,
    /// One of [`PHASES`] other than `before`.
    pub phase: String,
    /// One of [`CONDITIONS`].
    pub cond: String,
    /// The block's value: words, a pattern, a number.
    pub param: String,
    /// One of [`HOWS`].
    pub how: String,
    /// What a fix puts in the place of what it found.
    pub replace: String,
    /// The user's note on the rule.
    pub note: String,
}

/// What the engine may know besides the text.
#[derive(Debug, Clone, Copy)]
pub struct Ctx<'a> {
    /// The user's latest message.
    pub user: &'a str,
    /// Whether this turn changed something and never checked it (09-2 FR-rule-18).
    pub unverified: bool,
}

/// A rule that matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// The rule.
    pub rule: i64,
    /// What it did: `fix`, `retry`, `ask` or `flag`.
    pub how: String,
    /// For a fix: what was there and what is there now (cut short).
    pub change: Option<(String, String)>,
}

/// What a list of rules made of a text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Applied {
    /// The text after every fix.
    pub text: String,
    /// Every rule that matched.
    pub hits: Vec<Hit>,
    /// Rules that failed, with the reason; the text is kept as it was for them (FR-rule-7).
    pub errors: Vec<(i64, String)>,
    /// The strongest rule that still found something: the answer must be written again.
    pub retry: Option<i64>,
    /// Else a rule that asks the user.
    pub ask: Option<i64>,
    /// Rules that only mark.
    pub flags: Vec<i64>,
}

/// Why a text rule is refused: a code the web translates.
pub fn check_text_rule(
    phase: &str,
    cond: &str,
    param: &str,
    how: &str,
    replace: &str,
) -> Result<(), &'static str> {
    if !PHASES.contains(&phase) || phase == "before" {
        return Err("bad_phase");
    }
    if !CONDITIONS.contains(&cond) {
        return Err("bad_action");
    }
    if !HOWS.contains(&how) || (how == "fix" && !FIXABLE.contains(&cond)) {
        return Err("bad_how");
    }
    if matches!(phase, "message" | "after") && matches!(how, "retry" | "ask") {
        return Err("bad_how");
    }
    if cond == "model" && phase != "reply" {
        return Err("bad_phase");
    }
    if param.trim().is_empty() || param.len() > 500 || replace.len() > 500 {
        return Err("bad_target");
    }
    match cond {
        "contains" | "pattern" => cond::pattern_of(cond, param).map(|_| ())?,
        "length" if param.trim().parse::<usize>().is_err() => return Err("bad_target"),
        _ => {}
    }
    Ok(())
}

/// The first place two texts differ, as short excerpts of each.
fn change(old: &str, new: &str) -> (String, String) {
    let (a, b): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
    let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suf = a[pre..]
        .iter()
        .rev()
        .zip(b[pre..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let cut = |v: &[char]| v[pre..v.len() - suf].iter().take(60).collect::<String>();
    (cut(&a), cut(&b))
}

/// Run the rules of one moment over a text. Fixes run first, in the order of the list, so a text
/// fixed twice comes out as it did once; then the rules that look at the fixed text.
pub fn apply(rules: &[TextRule], phase: &str, text: &str, ctx: &Ctx<'_>) -> Applied {
    let mut out = Applied {
        text: text.to_owned(),
        ..Applied::default()
    };
    let mine: Vec<&TextRule> = rules.iter().filter(|r| r.phase == phase).collect();
    for r in mine.iter().filter(|r| r.how == "fix") {
        match cond::fix(r, &out.text, ctx) {
            Ok(new) if new != out.text => {
                let ch = change(&out.text, &new);
                out.text = new;
                out.hits.push(Hit {
                    rule: r.id,
                    how: "fix".into(),
                    change: Some(ch),
                });
            }
            Ok(_) => {}
            Err(e) => out.errors.push((r.id, e.to_owned())),
        }
    }
    for r in mine.iter().filter(|r| r.how != "fix" && r.cond != "model") {
        match cond::matches(r, &out.text, ctx) {
            Ok(true) => {
                out.hits.push(Hit {
                    rule: r.id,
                    how: r.how.clone(),
                    change: None,
                });
                match r.how.as_str() {
                    "retry" => out.retry = out.retry.or(Some(r.id)),
                    "ask" => out.ask = out.ask.or(Some(r.id)),
                    _ => out.flags.push(r.id),
                }
            }
            Ok(false) => {}
            Err(e) => out.errors.push((r.id, e.to_owned())),
        }
    }
    out
}

/// Whether a rule does its job on a text the user wants it to catch (FR-rule-9): a fix changes it,
/// the others find something in it.
pub fn passes_case(rule: &TextRule, case: &str, ctx: &Ctx<'_>) -> bool {
    if rule.cond == "model" {
        // only the model can say; it is not asked when a rule is saved
        return true;
    }
    if rule.how == "fix" {
        cond::fix(rule, case, ctx).is_ok_and(|t| t != case)
    } else {
        cond::matches(rule, case, ctx).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests;
