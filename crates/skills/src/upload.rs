//! Skills that come from the browser (FR-skill-5): a zip, or the files of a folder.
//! Whatever is in them is only read here; `pack` decides whether it may be kept.

use std::io::Read;

use zip::ZipArchive;

use crate::error::{Error, Result};
use crate::pack::{self, Incoming, MAX_BYTES};

/// Entries of a zip this long or longer are refused before any is unpacked.
const MAX_ENTRIES: usize = 2000;

/// The files in a zip. A symbolic link is passed on as one (so it is refused),
/// and so is any path as written (`../x` is refused by `pack`, not hidden here).
pub fn from_zip(bytes: &[u8]) -> Result<Vec<Incoming>> {
    let bad = || Error::bad("skill_zip_bad", &[]);
    let mut zip = ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| bad())?;
    if zip.len() > MAX_ENTRIES {
        return Err(pack::too_big(zip.len(), 0));
    }
    let mut declared = 0usize;
    for i in 0..zip.len() {
        let f = zip.by_index_raw(i).map_err(|_| bad())?;
        declared = declared.saturating_add(usize::try_from(f.size()).unwrap_or(usize::MAX));
    }
    if declared > MAX_BYTES {
        return Err(pack::too_big(zip.len(), declared));
    }
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|_| bad())?;
        let name = f.name().map_err(|_| bad())?.into_owned();
        if f.is_dir() || name.starts_with("__MACOSX/") {
            continue;
        }
        let symlink = f.unix_mode().is_some_and(|m| m & 0o170_000 == 0o120_000);
        let mut content = Vec::new();
        f.by_ref()
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut content)
            .map_err(|_| bad())?;
        out.push(Incoming {
            path: name,
            content,
            symlink,
        });
    }
    Ok(strip_top(out))
}

/// The files of a folder the browser sent, with the paths it gave
/// (`xlsx/SKILL.md`, `xlsx/scripts/run.py`).
pub fn from_folder(files: Vec<(String, Vec<u8>)>) -> Vec<Incoming> {
    strip_top(
        files
            .into_iter()
            .map(|(path, content)| Incoming::new(path, content))
            .collect(),
    )
}

/// A zip or a folder usually holds the skill in one folder of its own; take that folder off.
fn strip_top(mut files: Vec<Incoming>) -> Vec<Incoming> {
    let first = |p: &str| p.split_once('/').map(|(a, _)| a.to_owned());
    let Some(top) = files.first().and_then(|f| first(&f.path)) else {
        return files;
    };
    if top == ".."
        || top == "."
        || !files
            .iter()
            .all(|f| first(&f.path).as_deref() == Some(&top))
    {
        return files;
    }
    for f in &mut files {
        f.path = f.path[top.len() + 1..].to_owned();
    }
    files
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use zip::write::SimpleFileOptions;

    use super::*;

    fn make(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, data) in entries {
            w.start_file(*name, SimpleFileOptions::default()).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn the_folder_a_zip_sits_in_is_taken_off() {
        let z = make(&[("xlsx/SKILL.md", b"a"), ("xlsx/scripts/run.py", b"b")]);
        let files = from_zip(&z).unwrap();
        let paths: Vec<_> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["SKILL.md", "scripts/run.py"]);
        let flat = from_zip(&make(&[("SKILL.md", b"a")])).unwrap();
        assert_eq!(flat[0].path, "SKILL.md");
    }

    #[test]
    fn a_path_that_climbs_out_is_passed_on_as_written() {
        let z = make(&[("SKILL.md", b"a"), ("../x", b"b")]);
        let files = from_zip(&z).unwrap();
        assert!(files.iter().any(|f| f.path == "../x"));
    }

    #[test]
    fn something_that_is_not_a_zip_is_refused() {
        let e = from_zip(b"not a zip").unwrap_err();
        assert_eq!(anybot_core::flat(&e.to_string()), "skill_zip_bad");
    }

    // NFR-skill-4
    #[test]
    fn a_symbolic_link_in_a_zip_is_passed_on_so_it_is_refused() {
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        w.start_file("SKILL.md", SimpleFileOptions::default())
            .unwrap();
        w.write_all(b"---\nname: a\ndescription: d\n---\nx")
            .unwrap();
        w.add_symlink("scripts/l", "/etc/passwd", SimpleFileOptions::default())
            .unwrap();
        let z = w.finish().unwrap().into_inner();
        let files = from_zip(&z).unwrap();
        assert!(files.iter().any(|f| f.symlink));
        assert!(crate::pack::pack(files).is_err());
    }

    #[test]
    fn mac_leftovers_are_skipped() {
        let z = make(&[("SKILL.md", b"a"), ("__MACOSX/._SKILL.md", b"b")]);
        assert_eq!(from_zip(&z).unwrap().len(), 1);
    }

    #[test]
    fn a_folder_loses_its_top_folder_too() {
        let files = from_folder(vec![
            ("x/SKILL.md".into(), b"a".to_vec()),
            ("x/a/b.md".into(), b"b".to_vec()),
        ]);
        assert_eq!(files[0].path, "SKILL.md");
        assert_eq!(files[1].path, "a/b.md");
    }
}
