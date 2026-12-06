//! Reading an old AnyBot data folder (wiki 22): only reads, never writes there, and turns what it finds into plain data and a preview.

mod chats;
mod convert;
mod extras;
mod model;
mod preview;
mod seal;
mod state;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;

use std::path::{Path, PathBuf};

pub use convert::thinking;
pub use model::{
    Old, OldBot, OldMcp, OldMemory, OldMessage, OldOther, OldPage, OldProvider, OldSkill,
    OldThread, OldVaultItem, Role, Secret, Skipped,
};
pub use preview::Preview;
pub use seal::{FileKeys, OldKey, OldKeys, SystemKeys, key_from_hex};

/// What can go wrong reading an old folder; `code` is what the web translates.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// No `state.json` in the folder.
    #[error("no state.json in {0}")]
    NoState(PathBuf),
    /// `state.json` is there but is not the old format.
    #[error("state.json in {0} cannot be read")]
    BadState(PathBuf),
    /// The old memory file could not be read.
    #[error("memory.db: {0}")]
    Memory(#[from] anybot_store::Error),
}

impl Error {
    /// The code the web shows a sentence for.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoState(_) => "import_no_state",
            Self::BadState(_) => "import_bad_state",
            Self::Memory(_) => "import_bad_memory",
        }
    }
}

/// Where the old version kept its data on this computer, if that folder has a `state.json`.
pub fn default_folder() -> Option<PathBuf> {
    let home = std::env::home_dir()?;
    let dir = if cfg!(target_os = "macos") {
        home.join("Library/Application Support/AnyBot")
    } else {
        home.join(".local/share/AnyBot")
    };
    dir.join("state.json").is_file().then_some(dir)
}

/// Read everything of the old folder. `work` is a folder of the new version
/// where the old memory file is copied to be read (the old one is not opened).
pub fn read(folder: &Path, keys: &dyn OldKeys, work: &Path) -> Result<Old, Error> {
    let state_path = folder.join("state.json");
    let raw = std::fs::read(&state_path).map_err(|_| Error::NoState(folder.to_path_buf()))?;
    let mut value: serde_json::Value =
        serde_json::from_slice(&raw).map_err(|_| Error::BadState(folder.to_path_buf()))?;
    let key = keys.find(folder);
    seal::open_all(&mut value, key.as_ref());
    let st: state::State =
        serde_json::from_value(value).map_err(|_| Error::BadState(folder.to_path_buf()))?;
    let (vault, vault_locked) = extras::vault(folder, key.as_ref());
    let mut switches = Vec::new();
    for (on, name) in [
        (st.direct_mode, "direct_mode"),
        (st.smart_mode, "smart_mode"),
        (st.always_approve, "always_approve"),
        (st.auto_review, "auto_review"),
    ] {
        if on {
            switches.push(name.to_owned());
        }
    }
    Ok(Old {
        folder: folder.to_path_buf(),
        screen_end: Some(st.remote.brain_id.clone()).filter(|b| !b.is_empty()),
        key_found: key.is_some(),
        providers: convert::providers(&st)
            .into_iter()
            .filter(|p| p.key != "chatgpt")
            .collect(),
        bots: st.bots.iter().map(|b| convert::bot(folder, b)).collect(),
        memories: memories(folder, &st, work)?,
        skills: extras::skills(folder, &st),
        vault,
        vault_locked,
        pages: extras::pages(&st),
        mcp: extras::mcp(&st),
        other: extras::other(&st),
        permission_switches: switches,
        chatgpt: st.providers.contains_key("chatgpt")
            || folder.join("providers/chatgpt.json").is_file(),
        skipped: extras::skipped(folder),
    })
}

/// `memory.db` first, then the copies in `state.json` and 「關於你」, each text once.
fn memories(folder: &Path, st: &state::State, work: &Path) -> Result<Vec<OldMemory>, Error> {
    let mut out: Vec<OldMemory> = Vec::new();
    let mut add = |bot: u64, text: &str| {
        let text = text.trim();
        if !text.is_empty() && !out.iter().any(|m| m.bot == bot && m.text == text) {
            out.push(OldMemory {
                bot,
                text: text.to_owned(),
            });
        }
    };
    let db = folder.join("memory.db");
    if db.is_file() {
        for r in anybot_store::read_old_memories(&db, work)? {
            add(u64::try_from(r.bot).unwrap_or(0), &r.text);
        }
    }
    for b in &st.bots {
        for m in &b.memories {
            add(b.id, m);
        }
    }
    for m in &st.about_you {
        add(0, m);
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
