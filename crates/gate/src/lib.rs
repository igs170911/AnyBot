//! The permission gate (#113, wiki 09): three modes per Bot, rules in the
//! database, block > ask > allow, the approval card, permits.
//!
//! [`PermissionGate`] implements [`anybot_tools::Gate`]. Every tool run asks it
//! first (`check`); it answers with a permit, a refusal with its reason, or
//! waits for the user at an approval card. A tool the rules block for good
//! is hidden from the model (`hides`, FR-loop-2).

mod ask;
mod draft;
mod dry;
mod extract;

mod judge;
mod matcher;
mod narrow;
mod path;
mod permit;
mod protect;
mod sandbox;
mod shell;
mod try_it;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anybot_core::Mode;
use anybot_store::{Db, GateRule, NewEvent, ViewCtx};
use serde_json::{Value, json};
use tokio::sync::oneshot;

pub use anybot_core::SandboxRules;
pub use ask::{Answer, Choice};
pub use extract::{Where, attachment};
pub use judge::{Call, Judgement, Why, judge_call, judge_read};
pub use matcher::{Base, Outcome, judge};
pub use permit::{Claims, PERMIT_TTL_MS, Permit, PermitError, Permits};
pub use sandbox::sandbox_rules;
pub use try_it::TryInput;

use anybot_tools::{BoxFuture, Gate, GateCall, Verdict};

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Cards that wait, by thread, turn and call (turn numbers are per thread).
type Waiters = Mutex<HashMap<(i64, i64, String), oneshot::Sender<Answer>>>;

struct Inner {
    db: Db,
    home: PathBuf,
    /// AnyBot's own data folder: closed to every Bot in every mode.
    own: PathBuf,
    /// Cards that wait, by turn and call.
    pending: Waiters,
    /// What the user refused in each turn (FR-gate-16).
    refused: Mutex<HashMap<(i64, i64), HashSet<String>>>,
    /// Each Bot's mode and rules as of the last time its tools were listed.
    snapshot: Mutex<HashMap<i64, (Mode, Vec<GateRule>)>>,
    permits: Permits,
    timeout: Option<Duration>,
    /// What the sandbox reads (#115).
    closed: Arc<sandbox::ClosedState>,
}

/// The gate. Cheap to clone.
#[derive(Clone)]
pub struct PermissionGate {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for PermissionGate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PermissionGate")
    }
}

/// What a call is judged with, read fresh for every call (FR-gate-2).
pub(crate) struct Setup {
    pub(crate) mode: Mode,
    pub(crate) rules: Vec<GateRule>,
    pub(crate) work: PathBuf,
}

impl PermissionGate {
    /// A gate on `db`. `home` is what `~` means in rules and paths.
    pub fn new(db: Db, home: PathBuf) -> Self {
        Self {
            inner: Arc::new(Inner {
                own: anybot_tools::paths::data_dir(&db),
                db,
                home,
                pending: Mutex::new(HashMap::new()),
                refused: Mutex::new(HashMap::new()),
                snapshot: Mutex::new(HashMap::new()),
                permits: Permits::default(),
                timeout: None,
                closed: Arc::default(),
            }),
        }
    }

    /// Wait this long at a card instead of the setting (tests).
    #[must_use]
    pub fn with_timeout(self, wait: Duration) -> Self {
        let i = &self.inner;
        Self {
            inner: Arc::new(Inner {
                db: i.db.clone(),
                home: i.home.clone(),
                own: i.own.clone(),
                pending: Mutex::new(HashMap::new()),
                refused: Mutex::new(HashMap::new()),
                snapshot: Mutex::new(HashMap::new()),
                permits: i.permits.clone(),
                timeout: Some(wait),
                closed: i.closed.clone(),
            }),
        }
    }

    /// Signs and checks permits.
    pub fn permits(&self) -> &Permits {
        &self.inner.permits
    }

    /// What the tools check their permit with (NFR-gate-1): only permits this
    /// gate signed pass.
    pub fn permit_check(&self) -> Arc<dyn anybot_tools::PermitCheck> {
        Arc::new(self.inner.permits.clone())
    }

    /// What `~` means.
    pub fn home(&self) -> &Path {
        &self.inner.home
    }

    async fn mode_of(&self, bot_id: i64) -> Mode {
        let ctx = ViewCtx {
            bot: Some(bot_id),
            device: None,
        };
        match self.inner.db.get_setting("bot.permission_mode", ctx).await {
            Ok((v, _)) => Mode::parse(v.as_str().unwrap_or("rules")),
            Err(_) => Mode::Rules,
        }
    }

    /// The Bot's work folder: its setting, or `~/AnyBot/<name>`.
    pub async fn work_folder(&self, bot_id: i64) -> PathBuf {
        anybot_tools::paths::work_dir(&self.inner.db, bot_id, &self.inner.home).await
    }

    pub(crate) async fn setup(&self, bot_id: i64) -> Result<Setup, anybot_store::Error> {
        let rules = self.inner.db.gate_rules(bot_id).await?;
        Ok(Setup {
            mode: self.mode_of(bot_id).await,
            rules,
            work: self.work_folder(bot_id).await,
        })
    }

    /// The rules of a Bot, with their ids (for the pages that name a rule).
    pub async fn rules_of(&self, bot_id: i64) -> Result<Vec<GateRule>, anybot_store::Error> {
        self.inner.db.gate_rules(bot_id).await
    }

    /// The paths the sandbox must keep closed for this Bot (FR-gate-18); #115
    /// builds the sandbox from it. Only AnyBot's own data in 「allow all」 mode.
    pub async fn sandbox_rules(
        &self,
        bot_id: i64,
        machine: &str,
    ) -> Result<SandboxRules, anybot_store::Error> {
        let s = self.setup(bot_id).await?;
        let open = s.mode == Mode::AllowAll;
        let at = (
            self.inner.home.as_path(),
            s.work.as_path(),
            self.inner.own.as_path(),
        );
        Ok(sandbox_rules(&s.rules, machine, open, at))
    }

    /// Whether a file the user attaches is blocked by an 「attachment」 rule
    /// (FR-chat-9); the rule's target is given if so.
    pub async fn attachment_blocked(&self, bot_id: i64, name: &str) -> Option<String> {
        let s = self.setup(bot_id).await.ok()?;
        if s.mode == Mode::AllowAll {
            return None;
        }
        let (home, work) = (self.inner.home.as_path(), s.work.as_path());
        let a = attachment(name);
        let v = judge(&s.rules, &a, "host", &Base { home, work });
        if v.outcome != Outcome::Block {
            return None;
        }
        let rule = s.rules.iter().find(|r| Some(r.id) == v.rule)?;
        let _ = self.inner.db.gate_note_hits(vec![rule.id]).await;
        Some(rule.target.clone())
    }

    pub(crate) async fn emit(&self, call: &GateCall, kind: &str, body: Value) {
        let mut e = NewEvent::new(kind, "gate", body.to_string());
        e.bot_id = Some(call.bot_id);
        e.thread_id = Some(call.thread_id);
        e.turn_id = Some(call.turn_id);
        e.step = Some(i64::from(call.step));
        // the log must never stop a call from being judged
        let _ = self.inner.db.append(e).await;
    }

    pub(crate) fn permit(&self, call: &GateCall) -> Verdict {
        Verdict::Allow(self.inner.permits.issue(
            call.bot_id,
            &call.call_id,
            &call.tool,
            &call.args,
            now_ms(),
        ))
    }

    fn refusal_key(call: &GateCall) -> String {
        format!("{}|{}", call.tool, call.args)
    }

    pub(crate) fn remember_refusal(&self, call: &GateCall) {
        if let Ok(mut m) = self.inner.refused.lock() {
            if m.len() > 200 {
                m.clear();
            }
            m.entry((call.thread_id, call.turn_id))
                .or_default()
                .insert(Self::refusal_key(call));
        }
    }

    /// Forget what the user refused in this thread: they said something since.
    fn forget_refusals(&self, thread_id: i64) {
        if let Ok(mut m) = self.inner.refused.lock() {
            m.retain(|(thread, _), _| *thread != thread_id);
        }
    }

    fn refused_before(&self, call: &GateCall) -> bool {
        self.inner.refused.lock().is_ok_and(|m| {
            m.get(&(call.thread_id, call.turn_id))
                .is_some_and(|s| s.contains(&Self::refusal_key(call)))
        })
    }

    /// The decision as one entry of the activity log (FR-gate-22).
    async fn log(
        &self,
        call: &GateCall,
        j: &Judgement,
        rules: &[GateRule],
        result: &str,
        by: &str,
    ) {
        let results: Vec<Value> = j
            .results
            .iter()
            .map(|(a, v)| {
                let note = v
                    .rule
                    .and_then(|id| rules.iter().find(|r| r.id == id))
                    .map(|r| r.note.clone());
                json!({
                    "category": a.category, "action": a.action, "target": a.target,
                    "outcome": v.outcome.name(), "rule": v.rule, "note": note,
                })
            })
            .collect();
        let body = json!({
            "id": call.call_id, "tool": call.tool, "mode": j.mode.name(), "why": j.why.code(),
            "machine": j.machine, "results": results, "result": result, "by": by,
        });
        self.emit(call, "gate.decided", body).await;
    }

    /// The reason a blocked call gives the model.
    fn blocked_reason(j: &Judgement, rules: &[GateRule]) -> String {
        if j.why == Why::OwnData {
            return "blocked: this is a protected place (AnyBot's own data folder, or a write to a shell startup file, ~/.ssh, .git/hooks or .git/config) that no rule and no mode opens. It cannot be done; do not retry it, and do not try another way to change it".to_owned();
        }
        let rule = j.rule.and_then(|id| rules.iter().find(|r| r.id == id));
        match rule {
            Some(r) => format!(
                "blocked by a permission rule ({} {} {}). It cannot be done; do not retry it, find another way",
                r.category, r.action, r.target
            ),
            None => "blocked by a permission rule".to_owned(),
        }
    }

    async fn decide(&self, call: &GateCall) -> Verdict {
        let (setup, broken) = match self.setup(call.bot_id).await {
            Ok(s) => (s, false),
            Err(_) => {
                let s = Setup {
                    mode: self.mode_of(call.bot_id).await,
                    rules: Vec::new(),
                    work: self.inner.home.clone(),
                };
                (s, true)
            }
        };
        let (home, work) = (self.inner.home.as_path(), setup.work.as_path());
        let own = self.inner.own.as_path();
        let c = Call {
            tool: &call.tool,
            category: call.category.as_deref(),
            args: &call.args,
        };
        let rules = (!broken).then_some(setup.rules.as_slice());
        let at = Where { home, work, own };
        let mut j = judge_read(setup.mode, rules, &c, &at, &Base { home, work });
        self.ask_if_unsandboxed(&mut j, &call.tool);
        if !broken {
            self.remember_closed(call.bot_id, &setup);
        }
        let _ = self.inner.db.gate_note_hits(j.rule_ids()).await;
        match j.outcome {
            Outcome::Allow => {
                self.log(call, &j, &setup.rules, "allow", "rule").await;
                self.permit(call)
            }
            Outcome::Block => {
                self.log(call, &j, &setup.rules, "block", "rule").await;
                Verdict::Deny(Self::blocked_reason(&j, &setup.rules))
            }
            Outcome::Ask => {
                if self.refused_before(call) {
                    j.why = Why::Refused;
                    self.log(call, &j, &setup.rules, "block", "refused_before")
                        .await;
                    return Verdict::Deny(
                        "the user already refused this exact call in this turn".into(),
                    );
                }
                let (verdict, by) = self.ask(call, &j, &setup.rules).await;
                let result = if matches!(verdict, Verdict::Allow(_)) {
                    "allow"
                } else {
                    "block"
                };
                self.log(call, &j, &setup.rules, result, by).await;
                verdict
            }
        }
    }

    /// Reload the rules and mode of a Bot: its list of tools is about to be made.
    async fn reload(&self, bot_id: i64) {
        let mode = self.mode_of(bot_id).await;
        let rules = self.inner.db.gate_rules(bot_id).await.unwrap_or_default();
        let work = self.work_folder(bot_id).await;
        self.remember_closed(
            bot_id,
            &Setup {
                mode,
                rules: rules.clone(),
                work,
            },
        );
        if let Ok(mut m) = self.inner.snapshot.lock() {
            m.insert(bot_id, (mode, rules));
        }
    }

    /// Whether a rule of the Bot blocks everything this tool does.
    fn is_hidden(&self, bot_id: i64, tool: &str) -> bool {
        let Ok(snap) = self.inner.snapshot.lock() else {
            return false;
        };
        let Some((mode, rules)) = snap.get(&bot_id) else {
            return false;
        };
        if *mode == Mode::AllowAll {
            return false;
        }
        let (category, action) = extract::scope_of(tool);
        let everything = |t: &str| matches!(t, "*" | "**" | "/**");
        rules.iter().any(|r| {
            let blocks = r.enabled && r.result == "block" && r.machine == "*";
            let same = if r.category == "tool" {
                r.target == tool
            } else {
                r.category == category
                    && (r.action == "*" || r.action == action)
                    && everything(&r.target)
            };
            blocks && same
        })
    }
}

impl Gate for PermissionGate {
    fn check<'a>(&'a self, call: &'a GateCall) -> BoxFuture<'a, Verdict> {
        Box::pin(self.decide(call))
    }

    fn would_allow<'a>(&'a self, call: &'a GateCall) -> BoxFuture<'a, bool> {
        Box::pin(self.allows_at_once(call))
    }

    fn hides(&self, bot_id: i64, tool: &str) -> bool {
        self.is_hidden(bot_id, tool)
    }

    fn user_spoke(&self, thread_id: i64) {
        self.forget_refusals(thread_id);
    }

    fn refresh<'a>(&'a self, bot_id: i64) -> BoxFuture<'a, ()> {
        Box::pin(self.reload(bot_id))
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod no_sandbox_tests;

#[cfg(test)]
mod bypass_tests;

#[cfg(test)]
mod compound_tests;

#[cfg(test)]
mod protected_tests;

#[cfg(test)]
mod narrow_tests;
