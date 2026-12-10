//! Large content (whole prompts, whole tool outputs) kept as files under
//! `<data>/blobs/`, named by the SHA-256 of the bytes: the same content is
//! kept once (ARCH-6, FR-act-3). Events keep only the hash. A blob not
//! written again for [`BLOB_KEEP`] is removed; the event stays and readers
//! show it as expired (FR-act-6).

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::Db;
use crate::error::{Error, Result};
use crate::files::{TEMP_PREFIX, clean_temp_files, sha_hex};

/// Folder under the data folder.
pub const BLOB_DIR: &str = "blobs";
/// How long a blob is kept after it was last written (FR-act-6).
pub const BLOB_KEEP: Duration = Duration::from_secs(30 * 24 * 3600);
/// Content at least this many bytes long goes to a blob instead of the event.
pub const BLOB_MIN: usize = 4 * 1024;

/// Whether `s` looks like a blob name (64 lowercase hex digits).
pub fn is_blob_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn path_in(dir: &Path, hash: &str) -> PathBuf {
    dir.join(&hash[..2]).join(hash)
}

/// Keep `data` in `dir` and return its hash. Content already there is not
/// written again, only marked as used now (so it lives another
/// [`BLOB_KEEP`]). Written under a temporary name and renamed when whole.
pub fn put_blob_in(dir: &Path, data: &[u8]) -> Result<String> {
    let hash = sha_hex(data);
    let file = path_in(dir, &hash);
    if file.exists() {
        let _ = std::fs::File::options()
            .append(true)
            .open(&file)
            .and_then(|f| f.set_modified(SystemTime::now()));
        return Ok(hash);
    }
    let sub = file.parent().unwrap_or(dir);
    std::fs::create_dir_all(sub).map_err(|e| Error::io(sub, e))?;
    let tmp = sub.join(format!("{TEMP_PREFIX}{hash}-{}", std::process::id()));
    // kept compressed when that is smaller: what a blob holds is mostly text
    let packed = crate::pack::pack_file(data);
    let put = std::fs::write(&tmp, packed.as_deref().unwrap_or(data))
        .and_then(|()| std::fs::rename(&tmp, &file));
    if let Err(e) = put {
        let _ = std::fs::remove_file(&tmp);
        return Err(Error::io(&file, e));
    }
    Ok(hash)
}

/// The bytes of a blob; `None` if it expired or never was (or the name is
/// not a blob name).
pub fn get_blob_in(dir: &Path, hash: &str) -> Option<Vec<u8>> {
    if !is_blob_hash(hash) {
        return None;
    }
    std::fs::read(path_in(dir, hash))
        .ok()
        .map(crate::pack::unpack_file)
}

/// Compress the blobs written before they were kept compressed: at most `limit` of them in this
/// run; how many were. A blob keeps the time it was last written (that is when it expires).
pub fn pack_blobs_in(dir: &Path, limit: usize) -> usize {
    let Ok(subs) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut n = 0;
    for sub in subs.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        for e in std::fs::read_dir(&sub).into_iter().flatten().flatten() {
            if n >= limit {
                return n;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if is_blob_hash(&name) && pack_one(&e.path()) {
                n += 1;
            }
        }
    }
    n
}

/// Rewrite one blob file compressed; whether it was (not if it is already, or would not get smaller).
fn pack_one(path: &Path) -> bool {
    let mut head = [0u8; 4];
    let plain = std::fs::File::open(path)
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head))
        .is_ok()
        && !crate::pack::is_packed_file(&head);
    let Some(bytes) = plain.then(|| std::fs::read(path).ok()).flatten() else {
        return false;
    };
    let Some(z) = crate::pack::pack_file(&bytes) else {
        return false;
    };
    let when = std::fs::metadata(path).and_then(|m| m.modified());
    let tmp = path.with_file_name(format!("{TEMP_PREFIX}pack-{}", std::process::id()));
    let done = std::fs::write(&tmp, &z)
        .and_then(|()| {
            let f = std::fs::File::options().append(true).open(&tmp)?;
            when.map_or(Ok(()), |t| f.set_modified(t))
        })
        .and_then(|()| std::fs::rename(&tmp, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done.is_ok()
}

/// The hash of the blob whose name starts with `prefix` (hex), if exactly
/// one is kept.
pub fn find_blob_in(dir: &Path, prefix: &str) -> Option<String> {
    if prefix.len() < 2 || !prefix.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut found = std::fs::read_dir(dir.join(&prefix[..2]))
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| is_blob_hash(n) && n.starts_with(prefix));
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// Remove blobs not written for `keep`, and half-written ones. Returns how
/// many blobs were removed.
pub fn sweep_blobs_in(dir: &Path, keep: Duration) -> usize {
    let Ok(subs) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut n = 0;
    for sub in subs.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        clean_temp_files(&sub, Duration::from_secs(3600));
        let Ok(list) = std::fs::read_dir(&sub) else {
            continue;
        };
        for e in list.flatten() {
            let old = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age >= keep);
            if old && std::fs::remove_file(e.path()).is_ok() {
                n += 1;
            }
        }
        // an emptied folder goes too; one still in use stays
        let _ = std::fs::remove_dir(&sub);
    }
    n
}

impl Db {
    /// `<data>/blobs`.
    pub fn blobs_folder(&self) -> PathBuf {
        self.path()
            .parent()
            .map_or_else(|| PathBuf::from(BLOB_DIR), |p| p.join(BLOB_DIR))
    }

    /// Keep `data` as a blob and return its hash (see [`put_blob_in`]).
    pub async fn put_blob(&self, data: Vec<u8>) -> Result<String> {
        let dir = self.blobs_folder();
        tokio::task::spawn_blocking(move || put_blob_in(&dir, &data))
            .await
            .map_err(|_| Error::WriterGone)?
    }

    /// The bytes of a blob; `None` once it expired.
    pub async fn get_blob(&self, hash: &str) -> Option<Vec<u8>> {
        let (dir, hash) = (self.blobs_folder(), hash.to_owned());
        tokio::task::spawn_blocking(move || get_blob_in(&dir, &hash))
            .await
            .ok()
            .flatten()
    }

    /// Compress the blobs that were written plain (see [`pack_blobs_in`]); how many.
    pub async fn pack_blobs(&self, limit: usize) -> usize {
        let dir = self.blobs_folder();
        tokio::task::spawn_blocking(move || pack_blobs_in(&dir, limit))
            .await
            .unwrap_or(0)
    }

    /// Remove the blobs older than [`BLOB_KEEP`] (FR-act-6). Returns how many.
    pub async fn sweep_blobs(&self) -> usize {
        let dir = self.blobs_folder();
        tokio::task::spawn_blocking(move || sweep_blobs_in(&dir, BLOB_KEEP))
            .await
            .unwrap_or(0)
    }
}
