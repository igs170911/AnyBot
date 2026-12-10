//! The stored files of all backups, kept once: a file of `files/` is named by
//! the hash of its content, so a folder `files/` next to the backups holds
//! each of them a single time however many backups need it. A compressed
//! backup only lists the names it needs; pruning removes the pool files no
//! remaining backup lists.

use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256};

use super::{file_name_ok, packed};
use crate::error::{Error, Result};
use crate::files::{TEMP_PREFIX, hex};

/// A pool file that no backup lists is only removed after this long: a backup being
/// written has put its files here before its own file is complete.
pub(crate) const GRACE: Duration = Duration::from_secs(3600);

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// The pool of the backups in `dir`.
pub(crate) fn of(dir: &Path) -> PathBuf {
    dir.join(super::FILES_DIR)
}

fn scratch(dir: &Path, name: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    dir.join(format!(".{name}.{}.{n}.part", std::process::id()))
}

/// Mark a pool file as used now, so it is not mistaken for a leftover.
fn touch(path: &Path) {
    let _ = File::options()
        .append(true)
        .open(path)
        .and_then(|f| f.set_modified(SystemTime::now()));
}

/// Put the files of `files_dir` that the pool does not have yet into `pool`; the names of
/// all of them (those that are gone since the listing are not needed any more).
pub(crate) fn add(files_dir: &Path, pool: &Path) -> Result<Vec<String>> {
    std::fs::create_dir_all(pool).map_err(|e| Error::io(pool, e))?;
    let mut names = Vec::new();
    for e in std::fs::read_dir(files_dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Ok(meta) = e.metadata() else { continue };
        if !file_name_ok(&name) || !meta.is_file() {
            continue;
        }
        let dest = pool.join(&name);
        if std::fs::metadata(&dest).is_ok_and(|m| m.len() == meta.len()) {
            touch(&dest);
            names.push(name);
            continue;
        }
        let tmp = scratch(pool, &name);
        if std::fs::copy(e.path(), &tmp).is_err() {
            let _ = std::fs::remove_file(&tmp);
            continue;
        }
        std::fs::rename(&tmp, &dest).map_err(|e| Error::io(&dest, e))?;
        names.push(name);
    }
    names.sort();
    Ok(names)
}

/// Copy `from` to `to` through a scratch name; a name that is a SHA-256 must be the hash of what is read.
fn copy_checked(from: &Path, to: &Path, name: &str) -> Result<()> {
    let tmp = scratch(
        to.parent().unwrap_or(Path::new(".")),
        &format!("{TEMP_PREFIX}{name}"),
    );
    let done = (|| -> std::io::Result<String> {
        let mut src = File::open(from)?;
        let mut out = File::create(&tmp)?;
        let mut sha = Sha256::new();
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = src.read(&mut buf)?;
            if n == 0 {
                break;
            }
            sha.update(&buf[..n]);
            out.write_all(&buf[..n])?;
        }
        out.sync_all()?;
        Ok(hex(&sha.finalize()))
    })();
    match done {
        Ok(h) if name.len() != 64 || h == name => {
            std::fs::rename(&tmp, to).map_err(|e| Error::io(to, e))
        }
        _ => {
            let _ = std::fs::remove_file(&tmp);
            Err(Error::BadBackup("backup_broken"))
        }
    }
}

/// Put the `names` from `pool` back into `files_dir` (one already there is the same content and stays).
/// A name missing from the pool, or whose content is not its hash, makes the backup unusable.
pub(crate) fn restore(pool: &Path, names: &[String], files_dir: &Path) -> Result<()> {
    std::fs::create_dir_all(files_dir).map_err(|e| Error::io(files_dir, e))?;
    for name in names {
        let dest = files_dir.join(name);
        if !dest.exists() {
            copy_checked(&pool.join(name), &dest, name)?;
        }
    }
    Ok(())
}

/// Remove the pool files of `dir` that no compressed backup there lists and that have not
/// been used for `grace`; how many went. Nothing is removed if a backup cannot be read:
/// not knowing what it needs, nothing can be said to be left over.
pub(crate) fn prune(dir: &Path, grace: Duration) -> usize {
    let mut needed: HashSet<String> = HashSet::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = e.path();
        let plain_name = e.file_name().to_string_lossy().starts_with('.');
        if plain_name || !path.is_file() || !packed::is_packed(&path) {
            continue;
        }
        match packed::read_header(&path) {
            Ok(Some(h)) => needed.extend(h.files),
            _ => return 0,
        }
    }
    let mut removed = 0;
    for e in std::fs::read_dir(of(dir)).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > grace);
        if file_name_ok(&name)
            && !needed.contains(&name)
            && old
            && std::fs::remove_file(e.path()).is_ok()
        {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_dir;

    #[test]
    fn a_file_is_kept_once_and_comes_back_checked() {
        let dir = temp_dir("pool");
        let (files, pool, back) = (dir.join("files"), dir.join("pool"), dir.join("back"));
        std::fs::create_dir_all(&files).unwrap();
        let sha = crate::files::sha_hex(b"hello");
        std::fs::write(files.join(&sha), b"hello").unwrap();
        std::fs::write(files.join("f00d"), b"free name").unwrap();
        std::fs::write(files.join("NotAName"), b"left out").unwrap();
        let names = add(&files, &pool).unwrap();
        let mut want = vec!["f00d".to_owned(), sha.clone()];
        want.sort();
        assert_eq!(names, want);
        assert_eq!(
            add(&files, &pool).unwrap(),
            names,
            "again: nothing is copied twice"
        );
        assert_eq!(std::fs::read_dir(&pool).unwrap().count(), 2);
        restore(&pool, &names, &back).unwrap();
        assert_eq!(std::fs::read(back.join(&sha)).unwrap(), b"hello");
        // damaged in the pool: refused, and nothing is left half-written
        std::fs::write(pool.join(&sha), b"hellO").unwrap();
        std::fs::remove_file(back.join(&sha)).unwrap();
        assert!(restore(&pool, &names, &back).is_err());
        assert!(!back.join(&sha).exists());
        // missing from the pool: refused
        std::fs::remove_file(pool.join("f00d")).unwrap();
        std::fs::remove_file(back.join("f00d")).unwrap();
        assert!(restore(&pool, &["f00d".to_owned()], &back).is_err());
    }

    #[test]
    fn only_unlisted_and_unused_files_are_pruned() {
        let dir = temp_dir("pool-prune");
        let pool = of(&dir);
        std::fs::create_dir_all(&pool).unwrap();
        for n in ["aa", "bb", "cc"] {
            std::fs::write(pool.join(n), n).unwrap();
        }
        let plain = dir.join("plain");
        std::fs::write(&plain, b"x").unwrap();
        let header = packed::Header {
            at_ms: 1,
            files: vec!["aa".to_owned()],
        };
        packed::write(&plain, &header, &dir.join("one.db.zst")).unwrap();
        // young: nothing goes, whoever lists it
        assert_eq!(prune(&dir, GRACE), 0);
        let old = SystemTime::now() - Duration::from_secs(7200);
        for n in ["aa", "bb"] {
            File::options()
                .append(true)
                .open(pool.join(n))
                .unwrap()
                .set_modified(old)
                .unwrap();
        }
        // bb is old and listed by nobody; aa is listed; cc is young
        assert_eq!(prune(&dir, GRACE), 1);
        assert!(pool.join("aa").exists() && !pool.join("bb").exists() && pool.join("cc").exists());
        // a backup that cannot be read: nothing is removed
        std::fs::write(
            dir.join("two.db.zst"),
            [0x50, 0x2A, 0x4D, 0x18, 0xFF, 0xFF, 0xFF, 0x00],
        )
        .unwrap();
        File::options()
            .append(true)
            .open(pool.join("aa"))
            .unwrap()
            .set_modified(old)
            .unwrap();
        std::fs::remove_file(dir.join("one.db.zst")).unwrap();
        assert_eq!(prune(&dir, GRACE), 0);
    }
}
