//! The approval card: asking the user and waiting (FR-gate-12 to 16).
//!
//! The card is the pair of events `gate.asked` (what, where, why, the drafted
//! rules) and `gate.answered` (which button, or that time ran out). The
//! step line shows 「等你允許」 for as long as [`PermissionGate::ask`] waits.

use std::sync::Arc;
use std::time::Duration;

use anybot_store::NewGateRule;
use serde_json::{Value, json};
use tokio::sync::oneshot;

use super::draft::drafts;
use super::judge::{Judgement, Why};
use super::{Inner, PermissionGate, now_ms};
use anybot_tools::{GateCall, Verdict};

/// A button of the card (FR-gate-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Allow this once.
    AllowOnce,
    /// Allow this kind from now on (grows a rule).
    AllowAlways,
    /// Refuse this once.
    DenyOnce,
    /// Block this kind from now on (grows a rule).
    DenyAlways,
}

impl Choice {
    /// The code in events and in the API.
    pub fn name(self) -> &'static str {
        match self {
            Self::AllowOnce => "allow_once",
            Self::AllowAlways => "allow_always",
            Self::DenyOnce => "deny_once",
            Self::DenyAlways => "deny_always",
        }
    }

    /// The button a code names.
    pub fn parse(s: &str) -> Option<Self> {
        [
            Self::AllowOnce,
            Self::AllowAlways,
            Self::DenyOnce,
            Self::DenyAlways,
        ]
        .into_iter()
        .find(|c| c.name() == s)
    }

    fn allows(self) -> bool {
        matches!(self, Self::AllowOnce | Self::AllowAlways)
    }
}

/// What the user pressed, with the rules of the drafts as edited.
#[derive(Debug, Clone)]
pub struct Answer {
    /// The button.
    pub choice: Choice,
    /// For the 「always」 buttons: the rules to add (their result is set here).
    pub rules: Vec<NewGateRule>,
}

/// How waiting ended.
enum Waited {
    Answer(Answer),
    TimedOut,
    Stopped,
}

/// Takes the call off the list of open cards, however waiting ends.
struct Open {
    inner: Arc<Inner>,
    key: (i64, i64, String),
}

impl Drop for Open {
    fn drop(&mut self) {
        if let Ok(mut m) = self.inner.pending.lock() {
            m.remove(&self.key);
        }
    }
}

/// The command or path as the card shows it.
fn shown(tool: &str, args: &Value) -> String {
    if tool == "anybot" {
        let text = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or("");
        let body = args
            .get("body")
            .map_or_else(String::new, |b| format!(" {b}"));
        return format!("{} {}{body}", text("method").to_uppercase(), text("path"));
    }
    for k in ["command", "path", "url", "app"] {
        if let Some(s) = args.get(k).and_then(Value::as_str) {
            return s.to_owned();
        }
    }
    match args {
        Value::Object(m) if m.is_empty() => tool.to_owned(),
        other => format!("{tool} {other}"),
    }
}

impl PermissionGate {
    /// The `gate.asked` body (FR-gate-12).
    fn card(
        &self,
        call: &GateCall,
        j: &Judgement,
        rules: &[anybot_store::GateRule],
        wait: Duration,
    ) -> Value {
        let actions: Vec<Value> = j
            .results
            .iter()
            .filter(|(a, _)| !a.block_only)
            .map(|(a, v)| {
                json!({ "category": a.category, "action": a.action, "target": a.target, "text": a.text, "outcome": v.outcome.name() })
            })
            .collect();
        let rule = j.rule.and_then(|id| rules.iter().find(|r| r.id == id)).map(|r| {
            json!({ "id": r.id, "category": r.category, "action": r.action, "target": r.target, "note": r.note })
        });
        let needs = j
            .results
            .iter()
            .filter(|(_, v)| v.outcome != super::matcher::Outcome::Allow)
            .map(|(a, _)| a);
        // a command nobody can read gets no rule: it would be asked again anyway
        let drafts: Vec<Value> = if j.why == Why::Unreadable {
            Vec::new()
        } else {
            drafts(needs)
                .iter()
                .map(super::draft::Draft::to_json)
                .collect()
        };
        let deadline = now_ms() + i64::try_from(wait.as_millis()).unwrap_or(i64::MAX);
        let mut card = json!({
            "id": call.call_id,
            "thread_id": call.thread_id,
            "tool": call.tool,
            "machine": j.machine,
            "mode": j.mode.name(),
            "why": j.why.code(),
            "risk": j.risk().as_str(),
            "unreadable": j.unreadable,
            "rule": rule,
            "shown": shown(&call.tool, &call.args),
            "actions": actions,
            "drafts": drafts,
            // false hides 「always allow」: its rule would not stop the next card
            "allow_always": !drafts.is_empty() && super::narrow::always_allow_helps(j),
            "deadline_ms": deadline,
        });
        // a login on a site it does not list: the card warns in red (FR-sec-15); on the screen the address may not be
        // readable at all, and the card says that instead
        if let Some((a, _)) = j.results.iter().find(|(a, _)| a.phishing) {
            let warning = if a.target.is_empty() {
                "unknown_site"
            } else {
                "phishing"
            };
            card["warning"] = json!(warning);
        }
        card
    }

    /// How long a card waits: the system setting, in minutes.
    async fn wait_time(&self) -> Duration {
        if let Some(d) = self.inner.timeout {
            return d;
        }
        let minutes = self
            .inner
            .db
            .get_setting("gate.ask_timeout_min", anybot_store::ViewCtx::default())
            .await
            .ok()
            .and_then(|(v, _)| v.as_u64())
            .unwrap_or(30);
        Duration::from_secs(minutes * 60)
    }

    /// Show the card and wait for the user. The verdict, and how it came about.
    pub(super) async fn ask(
        &self,
        call: &GateCall,
        j: &Judgement,
        rules: &[anybot_store::GateRule],
    ) -> (Verdict, &'static str) {
        let key = (call.thread_id, call.turn_id, call.call_id.clone());
        let wait = self.wait_time().await;
        let (tx, rx) = oneshot::channel();
        if let Ok(mut m) = self.inner.pending.lock() {
            m.insert(key.clone(), tx);
        }
        let _open = Open {
            inner: self.inner.clone(),
            key,
        };
        self.emit(call, "gate.asked", self.card(call, j, rules, wait))
            .await;
        let mut stop = call.stop.clone();
        let waited = tokio::select! {
            a = rx => a.map_or(Waited::Stopped, Waited::Answer),
            () = tokio::time::sleep(wait) => Waited::TimedOut,
            _ = stop.wait_for(|v| *v) => Waited::Stopped,
        };
        match waited {
            Waited::Answer(a) => self.answered(call, a).await,
            Waited::TimedOut => {
                self.emit(
                    call,
                    "gate.answered",
                    json!({ "id": call.call_id, "choice": "timeout" }),
                )
                .await;
                (
                    Verdict::Deny("no answer in time, counted as a refusal".into()),
                    "timeout",
                )
            }
            Waited::Stopped => {
                self.emit(
                    call,
                    "gate.answered",
                    json!({ "id": call.call_id, "choice": "stopped" }),
                )
                .await;
                (Verdict::Deny("stopped".into()), "stopped")
            }
        }
    }

    /// Carry out a button: grow the rules, remember a refusal, say so.
    async fn answered(&self, call: &GateCall, a: Answer) -> (Verdict, &'static str) {
        for r in a.rules {
            // the rules were checked when the answer came in
            let _ = self.inner.db.gate_add_rule(call.bot_id, r).await;
        }
        self.emit(
            call,
            "gate.answered",
            json!({ "id": call.call_id, "choice": a.choice.name() }),
        )
        .await;
        if a.choice.allows() {
            return (self.permit(call, false), a.choice.name());
        }
        self.remember_refusal(call);
        (
            Verdict::Deny("the user refused this".into()),
            a.choice.name(),
        )
    }

    /// Answer a card. `false` when no card waits for it (it timed out, was
    /// stopped, or was answered already); the error is a code for the web.
    pub fn answer(
        &self,
        thread_id: i64,
        turn_id: i64,
        call_id: &str,
        choice: Choice,
        edits: &[(String, String, String, String)],
    ) -> Result<bool, &'static str> {
        let result = match choice {
            Choice::AllowAlways => "allow",
            Choice::DenyAlways => "block",
            _ => "",
        };
        let mut rules = Vec::new();
        if !result.is_empty() {
            for (category, action, target, machine) in edits {
                anybot_core::check_rule(category, action, target, machine, result)?;
                rules.push(NewGateRule {
                    category: category.clone(),
                    action: action.clone(),
                    target: target.clone(),
                    machine: machine.clone(),
                    result: result.into(),
                    note: String::new(),
                    enabled: true,
                    hook: Default::default(),
                });
            }
        }
        let tx = self
            .inner
            .pending
            .lock()
            .ok()
            .and_then(|mut m| m.remove(&(thread_id, turn_id, call_id.to_owned())));
        Ok(tx.is_some_and(|tx| tx.send(Answer { choice, rules }).is_ok()))
    }
}

#[cfg(test)]
#[path = "ask_tests.rs"]
mod tests;
