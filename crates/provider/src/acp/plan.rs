//! Asking an agent how much of the subscription is left: a short session
//! that runs the agent's own usage command (it does not call the model).

use anybot_core::coded;
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};
use tokio::time::timeout;

use super::handshake::{needs_login, start_with};
use super::plan_parse::{claude_rows, codex_rows};
use super::turn::{Update, classify, refuse};
use super::wire::{Incoming, Peer};
use super::{Acp, Failure};
use crate::error::{ErrorKind, ProviderError};

/// How long the agent has to answer the usage command.
const LIMIT: Duration = Duration::from_secs(60);

/// One limit of the subscription.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlanRow {
    /// What it covers, in words, e.g. `5 小時`, `本週 · Opus`.
    pub label: String,
    /// Percent used, 0 to 100.
    pub used_percent: Option<f64>,
    /// When it resets, milliseconds since the Unix epoch.
    pub resets_at_ms: Option<i64>,
    /// The reset as the agent worded it, when it gave no exact time.
    pub reset_text: Option<String>,
    /// `normal`, `warning` or `critical`, when the agent says.
    pub severity: Option<String>,
}

/// What the agent said about its allowance.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Plan {
    /// The limits that could be read.
    pub rows: Vec<PlanRow>,
    /// The agent's own words, kept only when no row could be read.
    pub text: Option<String>,
}

/// Everything heard while the command ran.
#[derive(Default)]
struct Heard {
    rows: Vec<PlanRow>,
    text: String,
}

impl Heard {
    fn take(&mut self, method: &str, params: &Value) {
        match method {
            "_claude/sdkMessage" => {
                let report = params
                    .pointer("/message/usage_report")
                    .or_else(|| params.pointer("/usage_report"));
                if let Some(r) = report {
                    self.rows.extend(claude_rows(r));
                }
            }
            "session/update" => {
                if let Some(Update::Text(t)) = params.get("update").map(classify) {
                    self.text.push_str(&t);
                }
            }
            _ => {}
        }
    }

    fn into_plan(self) -> Plan {
        let text = self.text.trim();
        let rows = if self.rows.is_empty() {
            codex_rows(text)
        } else {
            self.rows
        };
        let text = (rows.is_empty() && !text.is_empty()).then(|| text.to_owned());
        Plan { rows, text }
    }
}

/// Send `command` and listen until the agent answers it.
async fn ask(peer: &mut Peer, session: &str, command: &str) -> Result<Plan, Failure> {
    let params = json!({ "sessionId": session, "prompt": [{ "type": "text", "text": command }] });
    let gone = |p: &Peer| Failure::Failed(super::handshake::gone_text(&p.stderr_tail()));
    let id = peer
        .request("session/prompt", params)
        .await
        .map_err(|_| gone(peer))?;
    let mut heard = Heard::default();
    let work = async {
        loop {
            match peer.recv().await {
                Incoming::Notification { method, params } => heard.take(&method, &params),
                Incoming::Request { id, method, .. } => {
                    let _ = refuse(peer, id, &method).await;
                }
                Incoming::Response { id: got, result } if got == id => {
                    return result.map(|_| ()).map_err(|e| {
                        if needs_login(&e) {
                            Failure::Login
                        } else {
                            Failure::Failed(coded("agent_error", &[("why", &e.message)]))
                        }
                    });
                }
                Incoming::Closed => return Err(gone(peer)),
                Incoming::Response { .. } => {}
            }
        }
    };
    match timeout(LIMIT, work).await {
        Ok(Ok(())) => Ok(heard.into_plan()),
        Ok(Err(f)) => Err(f),
        Err(_) => Err(Failure::Failed(coded("agent_no_answer_60", &[]))),
    }
}

impl Acp {
    /// Ask the agent for its remaining allowance: a short session in the
    /// `_probe` folder that runs its usage command; the program is ended
    /// afterwards. Kinds without such a command give `Unsupported`.
    pub async fn plan(&self) -> Result<Plan, ProviderError> {
        let kind = anybot_core::agent_kind(&self.spec.kind);
        let Some(command) = kind.and_then(|k| k.usage_command) else {
            return Err(ProviderError::new(ErrorKind::Unsupported));
        };
        // Claude Code only sends the structured report when asked to.
        let meta = (self.spec.kind == "claude")
            .then(|| json!({ "claudeCode": { "emitRawSDKMessages": true } }));
        let cwd = self.dir.join("_probe");
        let mut started = start_with(&self.spec, &cwd, self.wait, meta, None, None)
            .await
            .map_err(|f| self.spec.error(f))?;
        let got = ask(&mut started.peer, &started.session_id, command).await;
        started.peer.kill().await;
        got.map_err(|f| self.spec.error(f))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::Heard;

    #[test]
    fn text_is_kept_only_when_no_row_could_be_read() {
        let chunk = |t: &str| {
            json!({"update": {"sessionUpdate": "agent_message_chunk",
                              "content": {"type": "text", "text": t}}})
        };
        let mut h = Heard::default();
        h.take("session/update", &chunk("Plan: "));
        h.take("session/update", &chunk("unknown format"));
        let plan = h.into_plan();
        assert!(plan.rows.is_empty());
        assert_eq!(plan.text.as_deref(), Some("Plan: unknown format"));

        let mut h = Heard::default();
        h.take("session/update", &chunk("**5h:** 50% left"));
        let plan = h.into_plan();
        assert_eq!((plan.rows.len(), plan.text), (1, None));
    }
}
