//! Long output: the model gets the head and the tail; the whole is kept as a
//! blob (named by its SHA-256, kept once, 30 days: ARCH-6, FR-act-3/6) and
//! read back with `read_result`.

use std::path::PathBuf;
use std::time::Duration;

use anybot_store::{BLOB_KEEP, Db, find_blob_in, get_blob_in, put_blob_in};

use super::paths::data_dir;
use super::words;

/// Longest text given to the model, in characters (FR-files-9).
pub const MAX_CHARS: usize = 20_000;
/// Kept from each end when the output is cut.
const HALF: usize = MAX_CHARS / 2;
/// Most bytes kept of one output; the newest part (FR-files-10).
const MAX_STORED: usize = 10 * 1024 * 1024;
/// Ids of kept outputs start here: the first 10 hex digits of the blob's
/// hash added on top, so they never look like the ids of collapsed results
/// (event seqs) or of outputs kept before blobs (`tool-output/<id>.txt`).
pub(crate) const BLOB_ID_BASE: u64 = 10_000_000_000_000;
/// Hex digits of the hash in an id.
const ID_HEX: usize = 10;

fn blobs(db: &Db) -> PathBuf {
    data_dir(db).join(anybot_store::BLOB_DIR)
}

/// Outputs kept before blobs: `<id>.txt`, read back until they expire.
fn legacy_dir(db: &Db) -> PathBuf {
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

/// The id the model is given for a blob.
fn id_of(hash: &str) -> Option<u64> {
    u64::from_str_radix(hash.get(..ID_HEX)?, 16)
        .ok()
        .map(|n| BLOB_ID_BASE + n)
}

/// Keep `full` and say under which id, and how many characters of its
/// start were left out (only the newest part of a huge output is kept).
fn save(db: &Db, full: &str) -> Option<(u64, usize)> {
    let kept = newest(full, MAX_STORED);
    let hash = put_blob_in(&blobs(db), kept.as_bytes()).ok()?;
    Some((
        id_of(&hash)?,
        full[..full.len() - kept.len()].chars().count(),
    ))
}

/// Remove outputs kept before blobs once they are older than the blobs'
/// [`BLOB_KEEP`]. Returns how many.
pub fn sweep_legacy_outputs(db: &Db) -> usize {
    sweep_dir(&legacy_dir(db), BLOB_KEEP)
}

fn sweep_dir(dir: &PathBuf, keep: Duration) -> usize {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut n = 0;
    for e in rd.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > keep);
        if old && std::fs::remove_file(e.path()).is_ok() {
            n += 1;
        }
    }
    n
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
    let text = if id >= BLOB_ID_BASE {
        let prefix = format!("{:0width$x}", id - BLOB_ID_BASE, width = ID_HEX);
        let dir = blobs(db);
        let bytes = find_blob_in(&dir, &prefix).and_then(|h| get_blob_in(&dir, &h))?;
        String::from_utf8_lossy(&bytes).into_owned()
    } else {
        std::fs::read_to_string(legacy_dir(db).join(format!("{id}.txt"))).ok()?
    };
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
