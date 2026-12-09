//! A profile's caches are emptied before the browser starts when they have grown too big:
//! the browser fills them again as needed, and logins and cookies live elsewhere.

use std::path::Path;

/// The most a profile's page cache may take on disk (also given to the browser as its limit).
pub(super) const CACHE_BYTES: u64 = 64 * 1024 * 1024;

/// The cache folders of a profile and how big each may be when the browser starts. The page
/// cache keeps to its limit by itself once started with it; the compiled-script cache has no
/// switch, so it is only ever cut here.
const CACHES: &[(&str, u64)] = &[
    ("Default/Cache", 2 * CACHE_BYTES),
    ("Default/Code Cache", CACHE_BYTES),
];

/// Bytes of the files under `dir`, counted until they pass `stop`.
fn size(dir: &Path, stop: u64) -> u64 {
    let mut total = 0;
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        let Ok(list) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in list.flatten() {
            match e.metadata() {
                Ok(m) if m.is_dir() => todo.push(e.path()),
                Ok(m) => total += m.len(),
                Err(_) => {}
            }
        }
        if total > stop {
            break;
        }
    }
    total
}

/// Empty the caches of the profile in `user_data_dir` that are over their size.
pub(super) fn trim(user_data_dir: &Path) {
    for (name, most) in CACHES {
        let dir = user_data_dir.join(name);
        if size(&dir, *most) > *most {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_cache_over_its_size_is_emptied() {
        let dir = anybot_store::scratch::path("browser-tests", "caches");
        let _ = std::fs::remove_dir_all(&dir);
        let big = dir.join("Default/Code Cache/js");
        let small = dir.join("Default/Cache/Cache_Data");
        std::fs::create_dir_all(&big).unwrap();
        std::fs::create_dir_all(&small).unwrap();
        let f = std::fs::File::create(big.join("a")).unwrap();
        f.set_len(CACHE_BYTES + 1).unwrap();
        std::fs::write(small.join("b"), "x").unwrap();
        std::fs::write(dir.join("Default/Cookies"), "login").unwrap();
        trim(&dir);
        assert!(!dir.join("Default/Code Cache").exists());
        assert!(small.join("b").exists());
        assert!(dir.join("Default/Cookies").exists());
        // a profile that does not exist yet is fine
        trim(&dir.join("none"));
    }
}
