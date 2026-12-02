//! Long output: the model gets the head and the tail, the whole is kept on disk for a week.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use anybot_store::Db;

use super::paths::data_dir;
use super::words;

/// Longest text given to the model, in characters (FR-files-9).
pub const MAX_CHARS: usize = 20_000;
/// Kept from each end when the output is cut.
const HALF: usize = MAX_CHARS / 2;
/// Most bytes kept of one output; the newest part (FR-files-10).
const MAX_STORED: usize = 10 * 1024 * 1024;
const KEEP: Duration = Duration::from_secs(7 * 24 * 3600);
/// Ids start here so that they never look like the ids of collapsed results.
const FIRST_ID: u64 = 1_000_000_001;

static LOCK: Mutex<()> = Mutex::new(());

fn dir(db: &Db) -> PathBuf {
    data_dir(db).join("tool-output")
}

/// The last `max` bytes of `text`, cut at a character.
fn newest(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut from = text.len() - max;
    while !text.is_char_boundary(from) {
        from += 1;
    }
    &text[from..]
}

fn sweep(dir: &PathBuf) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|age| age > KEEP);
        if old {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Keep `full` and say under which id, and how many characters of its
/// start were left out (only the newest part of a huge output is kept).
fn save(db: &Db, full: &str) -> Option<(u64, usize)> {
    let dir = dir(db);
    let _guard = LOCK.lock().ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    sweep(&dir);
    let last = std::fs::read_dir(&dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            e.file_name()
                .to_str()?
                .strip_suffix(".txt")?
                .parse::<u64>()
                .ok()
        })
        .max()
        .unwrap_or(FIRST_ID - 1);
    let id = last.max(FIRST_ID - 1) + 1;
    let kept = newest(full, MAX_STORED);
    std::fs::write(dir.join(format!("{id}.txt")), kept).ok()?;
    Some((id, full[..full.len() - kept.len()].chars().count()))
}

/// `full` as the model gets it: itself if short, else head and tail with a
/// pointer to the whole.
pub fn for_model(db: &Db, full: &str) -> String {
    let total = full.chars().count();
    if total <= MAX_CHARS {
        return full.to_owned();
    }
    let head: String = full.chars().take(HALF).collect();
    let tail: String = full.chars().skip(total - HALF).collect();
    let omitted = total - 2 * HALF;
    let note = match save(db, full) {
        Some((id, dropped)) => words::cut_notice(omitted, total, id, HALF.saturating_sub(dropped)),
        None => words::cut_notice_unsaved(omitted),
    };
    format!("{head}{note}{tail}")
}

/// A stored output, [`MAX_CHARS`] characters from `offset`. `None` when
/// there is no output with that id.
pub fn read_stored(db: &Db, id: u64, offset: usize) -> Option<String> {
    let text = std::fs::read_to_string(dir(db).join(format!("{id}.txt"))).ok()?;
    let total = text.chars().count();
    let part: String = text.chars().skip(offset).take(MAX_CHARS).collect();
    let left = total.saturating_sub(offset + MAX_CHARS);
    if left == 0 {
        return Some(part);
    }
    Some(format!(
        "{part}{}",
        words::result_more(left, offset + MAX_CHARS)
    ))
}

#[cfg(test)]
#[path = "output_tests.rs"]
mod tests;
