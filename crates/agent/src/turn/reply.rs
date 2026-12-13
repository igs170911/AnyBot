//! The rules that run when the answer is about to be sent (09-2, FR-rule-2): they are read when
//! the turn starts, and what they change is what is shown and kept. A rule that can send the
//! answer back or ask the user holds the answer until it has been checked.

mod check;
#[cfg(test)]
mod check_tests;
mod phases;
#[cfg(test)]
mod phases_tests;

use anybot_core::{Applied, Ctx, Run, Stream, TextRule, apply, coded};
use anybot_store::{Db, engine_rule};
use serde_json::json;

use super::Turn;
use crate::error::Result;

/// The rules about text in force for the Bot answering, and the user's message they read.
#[derive(Debug, Default)]
pub(super) struct Replies {
    pub(super) rules: Vec<TextRule>,
    pub(super) user: String,
    /// The answer is held until it is checked (a rule may send it back or ask).
    pub(super) hold: bool,
    /// What the model said, before the rules: the text of every step kept so far.
    pub(super) raw: String,
    /// Words of the step that wait for the check.
    pub(super) held: String,
    /// Where the current step's words began in `raw`.
    pub(super) mark: usize,
    /// How many times the answer was sent back.
    pub(super) retries: u32,
    /// How many times the model was asked about a rule.
    pub(super) asked: u32,
    /// The user's message was already read by the rules of that moment.
    pub(super) message_done: bool,
    /// Fixes the words as they stream (when the answer is not held).
    stream: Option<Stream>,
    /// The tool calls of this turn, in the order they ended (for the check of FR-rule-18).
    runs: std::sync::Mutex<Vec<Run>>,
    /// This turn changed something and never checked it; worked out when the answer is checked.
    pub(super) unverified: bool,
    /// AnyBot stopped the external agent for something it did unasked: its last words say so, nothing to look at.
    pub(super) guarded: bool,
}

impl Replies {
    /// The rules of `bot`, and the latest message of the user in `thread`.
    pub(super) async fn load(db: &Db, bot: i64, thread: i64) -> Result<Self> {
        let rules: Vec<TextRule> = db
            .gate_text_rules(bot)
            .await?
            .iter()
            .map(engine_rule)
            .collect();
        let user = db.last_user_text(thread).await?.unwrap_or_default();
        let hold = rules
            .iter()
            .any(|r| r.phase == "reply" && (r.how == "retry" || r.how == "ask") && !goes_on(r));
        let stream = Some(Stream::new(&rules, &user));
        Ok(Self {
            rules,
            user,
            hold,
            stream,
            ..Self::default()
        })
    }

    pub(super) fn ctx(&self) -> Ctx<'_> {
        Ctx {
            user: &self.user,
            unverified: self.unverified,
        }
    }

    /// `text` as the rules of `phase` make it.
    pub(super) fn run(&self, phase: &str, text: &str) -> Applied {
        apply(&self.rules, phase, text, &self.ctx())
    }

    /// Write down how a tool call ended, and whether it came back with a picture of the result.
    pub(super) fn note_run(&self, name: &str, args_json: &str, ok: bool, pictured: bool) {
        let args: serde_json::Value = serde_json::from_str(args_json).unwrap_or_default();
        let arg = |key: &str| args.get(key).and_then(|v| v.as_str()).map(str::to_owned);
        let mut runs = self
            .runs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        runs.push(Run {
            name: name.to_owned(),
            action: arg("action"),
            ok,
            pictured,
            path: arg("path"),
            command: arg("command"),
        });
    }

    /// Whether the turn so far changed something and never checked it, and the answer does not say so.
    pub(super) fn check_unverified(&mut self, answer: &str) {
        let runs = self
            .runs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.unverified = !self.guarded && anybot_core::unverified(&runs, answer);
    }

    /// How many tool calls of this turn have ended.
    pub(super) fn ran(&self) -> usize {
        self.runs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len()
    }

    /// A step begins: its words are the ones a retry throws away.
    pub(super) fn begin_step(&mut self) {
        self.mark = self.raw.len();
    }
}

/// The built-in check that a change was looked at again (FR-rule-18) sends the turn on to look, it does not throw
/// the answer away: the words stream as they come and stay.
pub(super) fn goes_on(r: &TextRule) -> bool {
    r.note == "@unverified"
}

/// How a rule is named to the user: its own note, or what it is made of; the built-in ones have
/// words of their own in the web.
pub(super) fn label(r: &TextRule) -> String {
    match r.note.strip_prefix('@') {
        Some("unverified") => coded("rule_unverified", &[]),
        Some(code) => coded(&format!("rule_note_{code}"), &[]),
        None if !r.note.trim().is_empty() => r.note.clone(),
        None => format!("{}: {}", r.cond, r.param),
    }
}

/// The note under an answer a rule marked.
pub(super) fn flag_text(r: &TextRule) -> String {
    if r.note == "@unverified" {
        return coded("rule_unverified", &[]);
    }
    coded("rule_flag", &[("rule", &label(r))])
}

/// How a rule is named to the model.
pub(super) fn label_for_model(r: &TextRule) -> String {
    if r.note.trim().is_empty() || r.note.starts_with('@') {
        format!("{} {}", r.cond, r.param)
    } else {
        r.note.clone()
    }
}

impl Turn<'_> {
    /// The words of the answer the user sees: the rules' fixes, shown at once or, when the answer
    /// is held, after it was checked.
    pub(super) async fn show(&mut self, raw: &str) -> Result<()> {
        self.replies.raw.push_str(raw);
        if self.replies.hold {
            self.replies.held.push_str(raw);
            return Ok(());
        }
        let shown = match &mut self.replies.stream {
            Some(s) => s.feed(raw),
            None => raw.to_owned(),
        };
        self.emit_shown(shown).await
    }

    async fn emit_shown(&mut self, shown: String) -> Result<()> {
        if shown.is_empty() {
            return Ok(());
        }
        self.emit("text.delta", json!({ "text": shown })).await?;
        self.text.push_str(&shown);
        Ok(())
    }

    /// Show what was held back: the step is not going to be thrown away. (An answer that is
    /// checked first is held whole; the others only wait for a word to be finished.)
    pub(super) async fn release_reply(&mut self) -> Result<()> {
        let held = std::mem::take(&mut self.replies.held);
        let shown = if held.is_empty() {
            self.replies
                .stream
                .as_mut()
                .map(Stream::finish)
                .unwrap_or_default()
        } else {
            self.replies.run("reply", &held).text
        };
        self.emit_shown(shown).await
    }

    /// Run the reply rules over the whole answer: what they change is the text that is kept,
    /// each rule that matched is counted and written into the activity log (FR-rule-14), and a
    /// rule that failed is named (FR-rule-7).
    pub(super) async fn settle(&mut self) -> Result<()> {
        self.release_reply().await?;
        if self.replies.rules.is_empty() || self.replies.raw.is_empty() {
            return Ok(());
        }
        let got = self.replies.run("reply", &self.replies.raw.clone());
        let fixes: Vec<_> = got.hits.iter().filter(|h| h.how == "fix").collect();
        for h in &fixes {
            let mut body = json!({ "rule": h.rule, "phase": "reply", "how": h.how });
            if let Some((from, to)) = &h.change {
                body["from"] = json!(from);
                body["to"] = json!(to);
            }
            self.emit("rule.hit", body).await?;
        }
        let ids: Vec<i64> = fixes.iter().map(|h| h.rule).collect();
        self.agent.db().gate_note_hits(ids).await?;
        // the rules that send back, ask or mark reported their failures when they looked
        let only_fixes = Applied {
            errors: got
                .errors
                .iter()
                .filter(|(id, _)| {
                    self.replies
                        .rules
                        .iter()
                        .any(|r| r.id == *id && r.how == "fix")
                })
                .cloned()
                .collect(),
            ..Applied::default()
        };
        self.rule_errors(&only_fixes, "reply").await?;
        self.text = got.text;
        Ok(())
    }

    /// Add what the model said to `text.done` when the rules changed it, so the user can look at it.
    pub(super) fn keep_original(&self, body: &mut serde_json::Value) {
        if !self.replies.raw.is_empty() && self.replies.raw != self.text {
            body["original"] = json!(self.replies.raw);
        }
    }

    /// Write down the rules that failed; the text stays as it was for them (FR-rule-7).
    pub(super) async fn rule_errors(&self, got: &Applied, phase: &str) -> Result<()> {
        for (rule, why) in &got.errors {
            let body = json!({ "rule": rule, "phase": phase, "how": "error", "error": why });
            self.emit("rule.hit", body).await?;
            if let Some(r) = self.replies.rules.iter().find(|r| r.id == *rule) {
                let note = coded("rule_error", &[("rule", &label(r))]);
                self.emit("turn.note", json!({ "text": note })).await?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(note: &str) -> TextRule {
        TextRule {
            id: 1,
            phase: "reply".into(),
            cond: "emoji".into(),
            param: "*".into(),
            how: "flag".into(),
            replace: String::new(),
            note: note.into(),
        }
    }

    #[test]
    fn a_rule_is_named_by_its_note_or_by_what_it_is_made_of() {
        assert_eq!(label(&rule("no emoji")), "no emoji");
        assert_eq!(label(&rule("")), "emoji: *");
        assert!(label(&rule("@traditional")).contains("rule_note_traditional"));
        assert_eq!(label_for_model(&rule("@traditional")), "emoji *");
    }
}
