//! The person's attachments, copied into the Bot's work folder (`inbox/`), where read_file finds them.

use std::path::Path;

use anybot_store::Db;

/// A file name that cannot leave the folder.
fn safe_name(name: &str) -> String {
    let n: String = name
        .chars()
        .map(|c| {
            if c == '/' || c == '\\' || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let n = n.trim().trim_start_matches('.').to_owned();
    if n.is_empty() { "file".to_owned() } else { n }
}

/// A name not yet taken in `dir`: `a.txt`, `a (2).txt`, …
fn free_name(dir: &Path, name: &str) -> String {
    if !dir.join(name).exists() {
        return name.to_owned();
    }
    let (stem, ext) = name
        .rsplit_once('.')
        .map_or((name, String::new()), |(s, e)| (s, format!(".{e}")));
    (2..)
        .map(|n| format!("{stem} ({n}){ext}"))
        .find(|c| !dir.join(c).exists())
        .unwrap_or_else(|| name.to_owned())
}

/// Copy the stored file `src` (an attachment's bytes) into the Bot's
/// `<work folder>/inbox/` under `name`; the path the Bot reads it at,
/// relative to its work folder.
pub async fn save_to_inbox(
    db: &Db,
    bot_id: i64,
    src: &std::path::Path,
    name: &str,
) -> Result<String, String> {
    let work = super::paths::ensure_work_dir(db, bot_id).await?;
    let dir = work.join("inbox");
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| e.to_string())?;
    let name = free_name(&dir, &safe_name(name));
    tokio::fs::copy(src, dir.join(&name))
        .await
        .map_err(|e| e.to_string())?;
    Ok(format!("inbox/{name}"))
}

#[cfg(test)]
mod tests {
    use super::{free_name, safe_name};

    #[test]
    fn names_stay_inside_and_never_overwrite() {
        assert_eq!(safe_name("../../etc/passwd"), "_.._etc_passwd");
        assert_eq!(safe_name(".hidden"), "hidden");
        let dir = std::path::Path::new("/nonexistent-anybot-test");
        assert_eq!(free_name(dir, "a.txt"), "a.txt");
    }
}
