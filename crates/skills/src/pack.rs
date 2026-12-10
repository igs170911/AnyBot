//! Checking the files of a skill before it is stored (FR-skill-3, NFR-skill-4):
//! one bad path or a pack over the limits refuses the whole skill, and nothing is kept.

use std::collections::HashSet;

use anybot_store::SkillFile;

use crate::error::{Error, Result};
use crate::format::{self, Meta};

/// Most files in a skill.
pub const MAX_FILES: usize = 100;
/// Most bytes in a skill, all files together.
pub const MAX_BYTES: usize = 10 * 1024 * 1024;
const MB: usize = 1024 * 1024;

/// A file as it came in (an upload, a download, an edit).
#[derive(Debug, Clone)]
pub struct Incoming {
    /// Path as written.
    pub path: String,
    /// The bytes.
    pub content: Vec<u8>,
    /// It was a symbolic link in what it came from.
    pub symlink: bool,
}

impl Incoming {
    /// A regular file.
    pub fn new(path: impl Into<String>, content: impl Into<Vec<u8>>) -> Self {
        Self {
            path: path.into(),
            content: content.into(),
            symlink: false,
        }
    }
}

/// A skill that passed the checks.
#[derive(Debug, Clone)]
pub struct Packed {
    /// What its SKILL.md says.
    pub meta: Meta,
    /// Its files, with hashes.
    pub files: Vec<SkillFile>,
}

/// The refusal for a skill of `files` files and `bytes` bytes that is over the limits.
pub fn too_big(files: usize, bytes: usize) -> Error {
    Error::bad(
        "skill_too_big",
        &[
            ("files", &files.to_string()),
            ("mb", &bytes.div_ceil(MB).to_string()),
            ("max_files", &MAX_FILES.to_string()),
            ("max_mb", &(MAX_BYTES / MB).to_string()),
        ],
    )
}

fn secret_name(file: &str) -> bool {
    let low = file.to_lowercase();
    let ext = low.rsplit_once('.').map_or("", |(_, e)| e);
    matches!(ext, "pem" | "key") || low.contains("credentials")
}

/// Why `path` may not be in a skill, if it may not.
fn path_problem(path: &str) -> Option<&'static str> {
    if path.is_empty() || path.starts_with('/') || path.contains('\\') || path.contains('\0') {
        return Some("absolute");
    }
    let parts: Vec<&str> = path.split('/').collect();
    if parts
        .iter()
        .any(|p| p.is_empty() || *p == "." || *p == "..")
    {
        return Some("outside");
    }
    if parts.iter().any(|p| p.starts_with('.')) {
        return Some("hidden");
    }
    if parts.last().is_some_and(|f| secret_name(f)) {
        return Some("secret");
    }
    None
}

/// The skill of `files`, or why it is refused. `SKILL.md` must be at the top.
pub fn pack(files: Vec<Incoming>) -> Result<Packed> {
    let mut seen = HashSet::new();
    for f in &files {
        let why = if f.symlink {
            Some("symlink")
        } else if !seen.insert(f.path.clone()) {
            Some("twice")
        } else {
            path_problem(&f.path)
        };
        if let Some(why) = why {
            return Err(Error::bad(
                &format!("skill_path_{why}"),
                &[("path", &f.path)],
            ));
        }
    }
    let bytes: usize = files.iter().map(|f| f.content.len()).sum();
    if files.len() > MAX_FILES || bytes > MAX_BYTES {
        return Err(too_big(files.len(), bytes));
    }
    let md = files
        .iter()
        .find(|f| f.path == "SKILL.md")
        .ok_or_else(|| Error::bad("skill_no_md", &[]))?;
    let meta = format::parse(&String::from_utf8_lossy(&md.content))?;
    let files = files
        .into_iter()
        .map(|f| SkillFile::new(f.path, f.content))
        .collect();
    Ok(Packed { meta, files })
}

#[cfg(test)]
mod bug_props_tests;

#[cfg(test)]
mod tests {
    use super::*;

    const MD: &str = "---\nname: a\ndescription: d\n---\nbody";

    fn with(extra: Incoming) -> Vec<Incoming> {
        vec![Incoming::new("SKILL.md", MD), extra]
    }

    fn code_of(e: &Error) -> String {
        anybot_core::flat(&e.to_string())
    }

    // NFR-skill-4
    #[test]
    fn a_bad_path_refuses_the_whole_pack() {
        let bad = [
            ("../x.sh", "outside"),
            ("a/../../x", "outside"),
            ("/etc/passwd", "absolute"),
            ("C:\\x", "absolute"),
            (".env", "hidden"),
            ("scripts/.hidden.sh", "hidden"),
            ("keys/server.PEM", "secret"),
            ("scripts/id.key", "secret"),
            ("assets/aws-credentials.json", "secret"),
        ];
        for (path, why) in bad {
            let e = pack(with(Incoming::new(path, "x"))).unwrap_err();
            assert!(code_of(&e).contains(why), "{path}: {e}");
        }
        let link = Incoming {
            symlink: true,
            ..Incoming::new("scripts/l", "x")
        };
        assert!(pack(with(link)).is_err());
        assert!(pack(with(Incoming::new("SKILL.md", "twice"))).is_err());
    }

    // FR-skill-3
    #[test]
    fn too_many_files_or_bytes_is_refused_with_the_numbers() {
        let mut many = vec![Incoming::new("SKILL.md", MD)];
        many.extend((0..100).map(|i| Incoming::new(format!("references/{i}.md"), "x")));
        let e = pack(many).unwrap_err();
        assert_eq!(
            code_of(&e),
            "skill_too_big(files=101, max_files=100, max_mb=10, mb=1)"
        );
        let big = pack(with(Incoming::new("assets/big.bin", vec![0; MAX_BYTES])));
        assert!(code_of(&big.unwrap_err()).starts_with("skill_too_big"));
        let edge = pack(with(Incoming::new(
            "assets/ok.bin",
            vec![0; MAX_BYTES - MD.len()],
        )));
        assert!(edge.is_ok());
    }

    #[test]
    fn a_pack_needs_its_skill_md_at_the_top() {
        let e = pack(vec![Incoming::new("docs/SKILL.md", MD)]).unwrap_err();
        assert_eq!(code_of(&e), "skill_no_md");
        let ok = pack(with(Incoming::new("scripts/run.py", "print(1)"))).unwrap();
        assert_eq!(ok.meta.name, "a");
        assert_eq!(ok.files.len(), 2);
    }
}
