//! The file and command tools: read_file, edit_file, list_dir, search, send_file, shell, terminal.
//!
//! * The permission gate (#113) sees the raw arguments. For the file tools,
//!   and for `search` and `list_dir`, the target is `path` (or `paths`), see
//!   [`resolve_path`] for its real form; for `shell` it is `command`; for
//!   `terminal` it is `id` and `action`.
//! * The sandbox (#115) plugs in with [`Files::with_sandbox`].
//! * Every tool checks its permit before it runs (NFR-files-6): give the
//!   gate's check with [`Files::with_permit_check`]; until then every call is
//!   refused.
//! * Output the model gets is cut at `output::MAX_CHARS`; the whole is kept
//!   and read back with `read_result` (see `read_stored`).

mod activity;
mod announce;
mod document;
mod edit;
mod env;
mod group;
mod inbox;
mod jobs;
mod keep;
mod list;
mod output;
mod paths;
mod precheck;
mod pty;
mod read;
mod read_result;
pub mod repo;
mod search;
mod send;
mod shell;
mod suggest;
mod terminal;
mod vault;
mod watch;
mod words;
mod zip;

#[cfg(test)]
mod tests;

use std::path::Path;
use std::sync::Arc;

use anybot_store::{Db, Vault};
use serde_json::{Value, json};

use anybot_tools::{BoxFuture, Note, PermitCheck, RefuseAll, Tool, ToolContext, ToolOutput};

pub use anybot_tools::watchdog::WATCH_ARG;
pub use anybot_tools::{Hide, NoSandbox, Sandbox, SandboxCall};
pub use inbox::save_to_inbox;
pub use keep::{Changed, Changes, KeepError, Keeper, ReviewMark, Rewound, Since};
pub(crate) use output::read_stored;
pub use output::sweep_legacy_outputs;
pub use paths::{data_dir, ensure_work_dir, is_private, resolve_path, work_dir};
pub use watch::{end_leftovers, watch};

/// What the tools share.
#[derive(Clone)]
pub struct Files {
    vault: Option<Vault>,
    jobs: Arc<jobs::Jobs>,
    sandbox: Arc<dyn Sandbox>,
    hide: Option<Arc<dyn Hide>>,
    check: Arc<dyn PermitCheck>,
    watchdog: Option<std::path::PathBuf>,
}

impl std::fmt::Debug for Files {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Files")
    }
}

impl Files {
    /// Tools that fill in `{{secret:…}}` and hide secrets in output using `vault`.
    pub fn new(vault: Vault) -> Self {
        Self::with_vault(Some(vault))
    }

    /// Without secrets (placeholders stay as they are, nothing is masked).
    pub fn without_secrets() -> Self {
        Self::with_vault(None)
    }

    fn with_vault(vault: Option<Vault>) -> Self {
        Self {
            vault,
            jobs: Arc::default(),
            sandbox: Arc::new(NoSandbox),
            hide: None,
            check: Arc::new(RefuseAll),
            watchdog: None,
        }
    }

    /// Run commands inside `sandbox`.
    #[must_use]
    pub fn with_sandbox(mut self, sandbox: Arc<dyn Sandbox>) -> Self {
        self.sandbox = sandbox;
        self
    }

    /// Keep what `hide` says out of listings and searches.
    #[must_use]
    pub fn with_hide(mut self, hide: Arc<dyn Hide>) -> Self {
        self.hide = Some(hide);
        self
    }

    /// Start `program` (the AnyBot binary) as a watchdog next to every
    /// command, so the command ends when AnyBot dies (see [`watch`]).
    #[must_use]
    pub fn with_watchdog(mut self, program: std::path::PathBuf) -> Self {
        self.watchdog = Some(program);
        self
    }

    /// Check every permit with `check` (the gate's) before a tool runs.
    #[must_use]
    pub fn with_permit_check(mut self, check: Arc<dyn PermitCheck>) -> Self {
        self.check = check;
        self
    }

    /// The tools of this module (`read_result` is built in), each behind
    /// the permit check.
    pub fn tools(&self) -> Vec<Arc<dyn Tool>> {
        anybot_tools::guarded(self.unguarded_tools(), &self.check)
    }

    fn unguarded_tools(&self) -> Vec<Arc<dyn Tool>> {
        let mut tools: Vec<Arc<dyn Tool>> = vec![
            Arc::new(read_result::ReadResult),
            Arc::new(activity::ActivitySearch),
        ];
        tools.extend(self.file_tools());
        if let Some(vault) = &self.vault {
            tools.push(Arc::new(vault::VaultList {
                vault: vault.clone(),
            }));
        }
        tools
    }

    fn file_tools(&self) -> Vec<Arc<dyn Tool>> {
        use words as w;
        vec![
            self.tool(
                "read_file",
                (w::READ_FILE, w::READ_FILE_NOTES),
                read::schema(),
                read::run,
            ),
            self.tool(
                "edit_file",
                (w::EDIT_FILE, w::EDIT_FILE_NOTES),
                edit::schema(),
                edit::run,
            ),
            self.tool(
                "list_dir",
                (w::LIST_DIR, w::LIST_DIR_NOTES),
                list::schema(),
                list::run,
            ),
            self.tool(
                "search",
                (w::SEARCH, w::SEARCH_NOTES),
                search::schema(),
                search::run,
            ),
            self.tool(
                "send_file",
                (w::SEND_FILE, w::SEND_FILE_NOTES),
                send::schema(),
                send::run,
            ),
            self.tool(
                "shell",
                (w::SHELL, w::SHELL_NOTES),
                shell::schema(),
                shell::run,
            ),
            self.tool(
                "terminal",
                (w::TERMINAL, w::TERMINAL_NOTES),
                terminal::schema(),
                terminal::run,
            ),
        ]
    }

    /// End every background command of the Bot; how many were running
    /// (the 「停掉全部背景指令」 button).
    pub fn stop_all_background(&self, bot_id: i64) -> usize {
        self.jobs.stop_all(bot_id)
    }

    fn tool(
        &self,
        name: &'static str,
        (description, notes): (&'static str, &'static [Note]),
        schema: Value,
        run: fn(Files, Value, ToolContext) -> BoxFuture<'static, ToolOutput>,
    ) -> Arc<dyn Tool> {
        Arc::new(FileTool {
            name,
            description,
            notes,
            schema,
            run,
            files: self.clone(),
        })
    }

    /// `text` with every secret masked.
    async fn mask(&self, db: &Db, text: &str) -> String {
        let Some(v) = &self.vault else {
            return text.to_owned();
        };
        match v.redactor(db).await {
            Ok(r) => r.redact(text),
            Err(_) => text.to_owned(),
        }
    }

    fn hidden(&self, db: &Db, bot_id: i64, path: &Path) -> bool {
        paths::is_private(db, path) || self.hide.as_ref().is_some_and(|h| h.hidden(bot_id, path))
    }
}

struct FileTool {
    name: &'static str,
    description: &'static str,
    notes: &'static [Note],
    schema: Value,
    run: fn(Files, Value, ToolContext) -> BoxFuture<'static, ToolOutput>,
    files: Files,
}

impl Tool for FileTool {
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
    fn category(&self) -> Option<&str> {
        Some("files")
    }
    fn kind(&self) -> Option<&'static str> {
        match self.name {
            "read_file" | "list_dir" | "search" => Some("read"),
            "edit_file" => Some("write"),
            "shell" | "terminal" => Some("run"),
            "send_file" => Some("send"),
            _ => None,
        }
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        (self.run)(self.files.clone(), args, ctx)
    }
}

/// A string argument, or the model-facing complaint that it is missing.
fn arg_str<'a>(args: &'a Value, name: &str) -> Option<&'a str> {
    args.get(name).and_then(Value::as_str)
}

/// A schema of an object with these properties.
fn object(props: &Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": props, "required": required })
}
