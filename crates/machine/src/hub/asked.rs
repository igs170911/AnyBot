//! What the host answers when a hand asks about a call it is running (FR-mach-23, FR-sec-18).
//!
//! A hand may ask the host's gate about the steps of the browser (a page to
//! open, a secret to fill, a file to upload), and for the one secret the call
//! names, once, after the gate said yes. It cannot ask for anything else.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use anybot_store::machine_ref;
use anybot_tools::{GateCall, ToolContext, Verdict};
use serde_json::{Value, json};

use super::Hub;
use crate::ask::{CHECK, GATE, REVEAL, SECRET_INFO};
use crate::words;

static ASKS: AtomicU64 = AtomicU64::new(0);

/// The tools whose steps a hand may put to the gate.
const ASKABLE: &[&str] = &["browser", "read_file", "computer"];

/// What one call lets its hand ask for.
#[derive(Debug)]
pub(super) struct Rule {
    /// The secret the call names, if it is a `browser` or `computer` call that fills one.
    secret: Option<i64>,
    /// The call is a `browser` call: only it sends words.
    browser: bool,
    /// The gate said yes to filling it, and it was not handed over yet.
    approved: AtomicBool,
}

impl Rule {
    pub(super) fn of(tool: &str, args: &Value) -> Arc<Self> {
        let secret = matches!(tool, "browser" | "computer")
            .then(|| args["secret"].as_i64())
            .flatten();
        Arc::new(Self {
            browser: tool == "browser",
            secret,
            approved: AtomicBool::new(false),
        })
    }

    fn names(&self, body: &Value) -> Option<i64> {
        body["secret"]
            .as_i64()
            .filter(|id| Some(*id) == self.secret)
    }
}

fn error(text: &str) -> Value {
    json!({ "error": text })
}

impl Hub {
    /// The answer to one question of a hand about the call `ctx` is.
    pub(super) async fn answer(
        &self,
        machine: i64,
        ctx: &ToolContext,
        rule: &Rule,
        what: &str,
        body: Value,
    ) -> Value {
        match what {
            GATE => self.ask_gate(machine, ctx, rule, &body).await,
            SECRET_INFO => self.secret_info(ctx, rule, &body).await,
            REVEAL => self.reveal(ctx, rule, &body).await,
            CHECK => self.check_words(ctx, rule, &body).await,
            _ => error(words::no_such_question()),
        }
    }

    async fn ask_gate(&self, machine: i64, ctx: &ToolContext, rule: &Rule, body: &Value) -> Value {
        let tool = body["tool"].as_str().unwrap_or_default();
        let category = body["category"].as_str().map(str::to_owned);
        let mut args = body["args"].clone();
        let filling = category.as_deref() == Some("secret");
        if !ASKABLE.contains(&tool) || !args.is_object() || (filling && rule.names(&args).is_none())
        {
            return json!({ "allow": false, "reason": words::not_askable() });
        }
        args["machine"] = Value::String(machine_ref(machine));
        let call = GateCall {
            bot_id: ctx.bot_id,
            thread_id: ctx.thread_id,
            turn_id: ctx.turn_id,
            step: ctx.step,
            call_id: format!("{}~h{}", ctx.call_id, ASKS.fetch_add(1, Ordering::Relaxed)),
            tool: tool.to_owned(),
            category,
            args,
            stop: ctx.stop.clone(),
        };
        let gate = super::lock(&self.inner.gate).clone();
        match gate.check(&call).await {
            Verdict::Allow(_) => {
                if filling {
                    rule.approved.store(true, Ordering::SeqCst);
                }
                json!({ "allow": true })
            }
            Verdict::Deny(why) => json!({ "allow": false, "reason": why }),
        }
    }

    /// Read the words the hand's browser is about to send, as the host's own would be read.
    async fn check_words(&self, ctx: &ToolContext, rule: &Rule, body: &Value) -> Value {
        if !rule.browser {
            return error(words::not_askable());
        }
        let text = body["text"].as_str().unwrap_or_default();
        let check = super::lock(&self.inner.post_check).clone();
        let Some(check) = check else {
            return json!({});
        };
        match check.check(ctx, text).await {
            Ok(None) => json!({}),
            Ok(Some(why)) => json!({ "refused": why }),
            Err(why) => error(&why),
        }
    }

    async fn secret_info(&self, ctx: &ToolContext, rule: &Rule, body: &Value) -> Value {
        let Some(id) = rule.names(body) else {
            return error(words::not_askable());
        };
        let fills = super::lock(&self.inner.fills).clone();
        match fills.info(ctx, id).await {
            Ok(Some(i)) => {
                json!({ "found": true, "name": i.name, "kind": i.kind, "sites": i.sites })
            }
            Ok(None) => json!({ "found": false }),
            Err(why) => error(&why),
        }
    }

    async fn reveal(&self, ctx: &ToolContext, rule: &Rule, body: &Value) -> Value {
        let Some(id) = rule.names(body) else {
            return error(words::not_askable());
        };
        // once per yes of the gate
        if !rule.approved.swap(false, Ordering::SeqCst) {
            return error(words::not_approved());
        }
        let field = body["field"].as_str().unwrap_or_default();
        let purpose: String = body["purpose"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(200)
            .collect();
        let fills = super::lock(&self.inner.fills).clone();
        match fills.reveal(ctx, id, field, &purpose).await {
            Ok(value) => json!({ "value": value }),
            Err(why) => error(&why),
        }
    }
}
