//! `vault_list`: what a Bot may know of the saved logins, cards, contacts and command keys (FR-sec-10).
//!
//! It reads the list the 管理 page shows, which never holds a value: no
//! password, full card number, security code, two-step key or key value.

use anybot_store::{SecretInfo, Vault};
use serde_json::{Value, json};

use super::{arg_str, object, words};
use anybot_tools::{BoxFuture, Tool, ToolContext, ToolOutput};

/// Kinds a Bot may be told about; service keys are AnyBot's own.
const KINDS: &[&str] = &["login", "card", "contact", "command_key"];

pub(crate) struct VaultList {
    pub(super) vault: Vault,
}

/// `label: value` when the value is not empty.
fn part(label: &str, value: &str) -> Option<String> {
    (!value.is_empty()).then(|| format!("{label} {value}"))
}

fn text_of(meta: &Value, key: &str) -> String {
    meta[key].as_str().unwrap_or_default().to_owned()
}

/// One line of the answer; only the fields FR-sec-10 allows.
fn line(s: &SecretInfo) -> String {
    let sites: Vec<&str> = s.meta["sites"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let parts = [
        part(words::VAULT_SITE, &sites.join(", ")),
        part(words::VAULT_USER, &text_of(&s.meta, "username")),
        part(words::VAULT_BRAND, &text_of(&s.meta, "brand")),
        part(words::VAULT_LAST4, &text_of(&s.meta, "last4")),
        part(words::VAULT_EXPIRY, &text_of(&s.meta, "expiry")),
        part(
            words::VAULT_VARIABLE,
            s.env_name.as_deref().unwrap_or_default(),
        ),
        part(words::VAULT_HINT, &s.hint),
    ];
    let rest: Vec<String> = parts.into_iter().flatten().collect();
    format!("#{} [{}] {}  {}", s.id, s.kind, s.name, rest.join(" | "))
        .trim_end()
        .to_owned()
}

/// Whether this Bot may know of `s`: a command key only when the Bot is
/// ticked for it (FR-sec-8); logins, cards and contacts have no per-Bot list
/// (their use is asked at the gate when filling in, FR-sec-13).
fn for_bot(s: &SecretInfo, bot_id: i64) -> bool {
    s.kind != "command_key" || s.bots.contains(&bot_id)
}

fn matches(s: &SecretInfo, kind: Option<&str>, query: &str) -> bool {
    if !KINDS.contains(&s.kind.as_str()) || kind.is_some_and(|k| k != s.kind) {
        return false;
    }
    let q = query.to_lowercase();
    q.is_empty() || line(s).to_lowercase().contains(&q)
}

impl Tool for VaultList {
    fn name(&self) -> &str {
        "vault_list"
    }
    fn kind(&self) -> Option<&'static str> {
        Some("read")
    }
    fn description(&self) -> &str {
        words::VAULT_LIST
    }
    fn notes(&self) -> &[anybot_tools::Note] {
        words::VAULT_LIST_NOTES
    }
    fn schema(&self) -> Value {
        object(
            &json!({
                "kind": { "type": "string", "description": words::VAULT_KIND },
                "query": { "type": "string", "description": words::VAULT_QUERY },
            }),
            &[],
        )
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            let kind = arg_str(&args, "kind").filter(|k| !k.is_empty());
            if kind.is_some_and(|k| !KINDS.contains(&k)) {
                return ToolOutput::error(words::VAULT_BAD_KIND);
            }
            let query = arg_str(&args, "query").unwrap_or_default().trim();
            let Ok(all) = self.vault.list_secrets(&ctx.db).await else {
                return ToolOutput::error(words::VAULT_FAILED);
            };
            let lines: Vec<String> = all
                .iter()
                .rev()
                .filter(|s| for_bot(s, ctx.bot_id) && matches(s, kind, query))
                .map(line)
                .collect();
            if lines.is_empty() {
                return ToolOutput::ok(words::VAULT_NONE);
            }
            ToolOutput::ok(lines.join("\n"))
        })
    }
}

#[cfg(test)]
#[path = "vault_tests.rs"]
mod tests;
