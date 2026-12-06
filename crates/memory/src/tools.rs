//! The four tools of a Bot's memory: `recall`, `remember`, `update_note`, `forget` (FR-mem-21..25).

mod forget;
mod recall;
pub(crate) mod remember;
mod update;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use anybot_store::{Db, MemNote, Origin, Vault};
use anybot_tools::{BoxFuture, Note, PermitCheck, RefuseAll, Tool, ToolContext, ToolOutput};
use serde_json::{Value, json};

use crate::semantic::Semantic;
use crate::words;

type Run = fn(Memory, Value, ToolContext) -> BoxFuture<'static, ToolOutput>;

/// What the tools share: the vault whose secrets are never remembered.
#[derive(Clone)]
pub struct Memory {
    vault: Option<Vault>,
    check: Arc<dyn PermitCheck>,
    meaning: Option<Arc<Semantic>>,
}

impl std::fmt::Debug for Memory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Memory")
    }
}

impl Memory {
    /// Tools that refuse to remember a value of one of `vault`'s secrets.
    pub fn new(vault: Vault) -> Self {
        Self {
            vault: Some(vault),
            check: Arc::new(RefuseAll),
            meaning: None,
        }
    }

    /// Check every permit with `check` (the gate's) before a tool runs.
    #[must_use]
    pub fn with_permit_check(mut self, check: Arc<dyn PermitCheck>) -> Self {
        self.check = check;
        self
    }

    /// Search by meaning too, with `meaning` (FR-mem-14).
    #[must_use]
    pub fn with_meaning(mut self, meaning: Arc<Semantic>) -> Self {
        self.meaning = Some(meaning);
        self
    }

    /// The search by meaning, when there is one.
    pub fn meaning(&self) -> Option<&Semantic> {
        self.meaning.as_deref()
    }

    /// The four tools, each behind the permit check.
    pub fn tools(&self) -> Vec<Arc<dyn Tool>> {
        use words as w;
        let all: Vec<Arc<dyn Tool>> = vec![
            self.tool(
                "recall",
                Some("read"),
                (w::RECALL, w::RECALL_NOTES),
                recall::schema(),
                recall::run,
            ),
            self.tool(
                "remember",
                None,
                (w::REMEMBER, w::REMEMBER_NOTES),
                remember::schema(),
                remember::run,
            ),
            self.tool(
                "update_note",
                None,
                (w::UPDATE_NOTE, w::UPDATE_NOTE_NOTES),
                update::schema(),
                update::run,
            ),
            self.tool(
                "forget",
                None,
                (w::FORGET, w::FORGET_NOTES),
                forget::schema(),
                forget::run,
            ),
        ];
        anybot_tools::guarded(all, &self.check)
    }

    fn tool(
        &self,
        name: &'static str,
        kind: Option<&'static str>,
        (description, notes): (&'static str, &'static [Note]),
        schema: Value,
        run: Run,
    ) -> Arc<dyn Tool> {
        Arc::new(MemTool {
            name,
            kind,
            description,
            notes,
            schema,
            run,
            mem: self.clone(),
        })
    }

    /// Whether `text` holds the value of a secret (FR-mem-25, NFR-mem-10).
    pub(crate) async fn has_secret(&self, db: &Db, text: &str) -> bool {
        let Some(v) = &self.vault else { return false };
        // when the secrets cannot be read nothing is remembered
        v.redactor(db)
            .await
            .map_or(true, |r| r.redact(text) != text)
    }
}

struct MemTool {
    name: &'static str,
    kind: Option<&'static str>,
    description: &'static str,
    notes: &'static [Note],
    schema: Value,
    run: Run,
    mem: Memory,
}

impl Tool for MemTool {
    fn name(&self) -> &str {
        self.name
    }
    fn description(&self) -> &str {
        self.description
    }
    fn notes(&self) -> &[Note] {
        self.notes
    }
    fn schema(&self) -> Value {
        self.schema.clone()
    }
    fn kind(&self) -> Option<&'static str> {
        self.kind
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        (self.run)(self.mem.clone(), args, ctx)
    }
}

fn object(props: &Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required })
}

/// A string argument, trimmed; `None` when missing or empty.
fn text_arg<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// The time now, in milliseconds.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0))
}

/// Who writes a version: this Bot.
fn author(ctx: &ToolContext) -> String {
    format!("bot:{}", ctx.bot_id)
}

/// The message a note made now comes from: the person's latest in this thread.
async fn origin(ctx: &ToolContext) -> Option<Origin> {
    let seq = ctx
        .db
        .memory_user_message(ctx.thread_id)
        .await
        .ok()
        .flatten()?;
    Some(Origin {
        seq,
        thread_id: Some(ctx.thread_id),
        bot_id: Some(ctx.bot_id),
    })
}

/// A Bot works on its own notes and the ones for all Bots.
pub(crate) fn mine(note: &MemNote, bot: i64) -> bool {
    note.deleted_ms.is_none() && (note.scope == "all" || note.owner_bot == Some(bot))
}
