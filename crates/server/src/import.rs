//! Importing an old AnyBot folder (wiki 22): preview, a backup first, then everything written and recorded in the mapping table, taken back as a whole when it fails or when asked.

mod content;
mod make;
mod mcp_rows;
mod outputs;
mod report;
#[cfg(test)]
mod tests;
mod undo;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use anybot_core::Lang;
use anybot_legacy::{FileKeys, Old, OldKeys, Preview, SystemKeys};
use anybot_store::{Db, NewEvent};
use serde::Serialize;
use serde_json::{Value, json};

pub(crate) use report::Report;
pub(crate) use undo::{boot, undo};

use crate::state::AppState;

/// Where the old memory file is copied to be read, in the new data folder.
const WORK_DIR: &str = "tmp/import";

/// How a running import is doing (FR-mig-5: the page shows it).
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct Progress {
    /// The batch; 0 before it starts.
    pub batch: i64,
    /// `running`, `done` or `failed`.
    pub state: String,
    /// What it is on: `backup`, `providers`, `bots`, `threads`, `memory`, `skills`, `secrets`, `files`.
    pub step: String,
    /// Things done so far.
    pub done: usize,
    /// Things to do.
    pub total: usize,
    /// The code of what went wrong, when it failed.
    pub why: Option<String>,
}

/// The importer of a server: one import at a time, and where the old key comes from.
#[derive(Clone)]
pub(crate) struct Imports {
    progress: Arc<Mutex<Option<Progress>>>,
    keys: Arc<dyn OldKeys>,
}

impl std::fmt::Debug for Imports {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Imports").finish_non_exhaustive()
    }
}

impl Default for Imports {
    fn default() -> Self {
        // tests never ask the system keyring (AGENTS rule 8): only vault.key
        let keys: Arc<dyn OldKeys> = if cfg!(test) {
            Arc::new(FileKeys)
        } else {
            Arc::new(SystemKeys)
        };
        Self {
            progress: Arc::new(Mutex::new(None)),
            keys,
        }
    }
}

impl Imports {
    fn slot(&self) -> MutexGuard<'_, Option<Progress>> {
        self.progress.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// How the latest import of this run is doing.
    pub(crate) fn progress(&self) -> Option<Progress> {
        self.slot().clone()
    }

    fn running(&self) -> bool {
        self.slot().as_ref().is_some_and(|p| p.state == "running")
    }

    pub(crate) fn set(&self, f: impl FnOnce(&mut Progress)) {
        if let Some(p) = self.slot().as_mut() {
            f(p);
        }
    }

    /// Read the old folder (nothing is written anywhere).
    pub(crate) async fn read(&self, db: &Db, folder: &Path) -> Result<Old, String> {
        let (folder, keys) = (folder.to_path_buf(), self.keys.clone());
        let work = db.data_dir().join(WORK_DIR);
        tokio::task::spawn_blocking(move || anybot_legacy::read(&folder, keys.as_ref(), &work))
            .await
            .map_err(|_| "import_bad_state".to_owned())?
            .map_err(|e| e.code().to_owned())
    }
}

/// The folder as the mapping table knows it: its real path.
pub(crate) fn source_of(folder: &Path) -> String {
    std::fs::canonicalize(folder)
        .unwrap_or_else(|_| folder.to_path_buf())
        .display()
        .to_string()
}

/// The preview plus how many of each an earlier import of the same folder already brought.
pub(crate) async fn preview(state: &AppState, folder: &Path) -> Result<Value, String> {
    let old = state.imports().read(state.db(), folder).await?;
    let p: Preview = old.preview();
    let again = make::already(state.db(), &source_of(folder), &old).await;
    let mut v = serde_json::to_value(p).unwrap_or(Value::Null);
    v["already"] = json!(again);
    Ok(v)
}

/// Start an import of `folder` in the background; refused while one runs.
pub(crate) async fn start(state: &AppState, folder: PathBuf, lang: Lang) -> Result<(), String> {
    let old = state.imports().read(state.db(), &folder).await?;
    {
        let mut slot = state.imports().slot();
        if slot.as_ref().is_some_and(|p| p.state == "running") {
            return Err("import_busy".into());
        }
        *slot = Some(Progress {
            state: "running".into(),
            step: "backup".into(),
            total: report::total(&old),
            ..Progress::default()
        });
    }
    let state = state.clone();
    tokio::spawn(async move { run(&state, &folder, &old, lang).await });
    Ok(())
}

/// Back up, then bring everything; on failure take back what was made.
async fn run(state: &AppState, folder: &Path, old: &Old, lang: Lang) {
    let imports = state.imports().clone();
    if let Err(e) = crate::backup::back_up(state.db(), false).await {
        eprintln!("import: the backup before it failed: {e}");
        imports.set(|p| {
            p.state = "failed".into();
            p.why = Some("import_backup".into());
        });
        return;
    }
    let source = source_of(folder);
    let batch = match state.db().import_start(&source).await {
        Ok(b) => b,
        Err(e) => {
            eprintln!("import: could not start a batch: {e}");
            imports.set(|p| p.state = "failed".into());
            return;
        }
    };
    imports.set(|p| p.batch = batch);
    let mut job = make::Job::new(state, batch, &source, lang);
    let made = job.all(old).await;
    let (end, why) = match made {
        Ok(()) => ("done", None),
        Err(e) => {
            eprintln!("import {batch} failed, taking it back: {e}");
            let _ = undo(state, batch, "failed").await;
            ("failed", Some(e))
        }
    };
    let report = job.report.to_json();
    let _ = state
        .db()
        .import_finish(batch, end, Some(report.clone()))
        .await;
    let mut body = json!({ "batch": batch, "state": end, "counts": report["counts"] });
    if let Some(w) = &why {
        body["why"] = json!(w);
    }
    let _ = state
        .db()
        .append(NewEvent::new("import.done", "user", body.to_string()))
        .await;
    imports.set(|p| {
        p.state = end.into();
        p.why = why.clone();
    });
}

/// Is an import running in this server now?
pub(crate) fn busy(state: &AppState) -> bool {
    state.imports().running()
}
