//! The compressed backup file: one file that starts with a small frame zstd
//! readers skip (when the backup was made and which stored files it needs)
//! and goes on with the zstd frame of the database snapshot. The header is
//! what listing and pruning read, so they never decompress anything.
//! The stored files are not in it: they are kept once for all backups in the
//! pool next to it (see `pool`).

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use serde_json::{Value, json};

use super::file_name_ok;
use crate::error::{Error, Result};

/// Magic number of a zstd skippable frame (the first of the sixteen), as it is written.
const SKIPPABLE: [u8; 4] = 0x184D_2A50u32.to_le_bytes();
/// Magic number of an ordinary zstd frame.
const FRAME: [u8; 4] = 0xFD2F_B528u32.to_le_bytes();
/// A header is never bigger than this: a bigger one is not ours.
const HEADER_MAX: usize = 64 * 1024 * 1024;
/// zstd's fastest level: a backup runs beside everything else and should not take the cores for long.
const LEVEL: i32 = 1;

/// What the start of a compressed backup says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Header {
    /// When the snapshot was taken (ms).
    pub at_ms: i64,
    /// Names of the stored files it needs, kept in the pool.
    pub files: Vec<String>,
}

/// Whether `path` is a compressed backup (and not a plain SQLite file): by what it starts with.
pub(crate) fn is_packed(path: &Path) -> bool {
    let mut head = [0u8; 4];
    File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && (head == SKIPPABLE || head == FRAME)
}

/// Compress the plain database file `plain` into `out`, behind `header`.
pub(crate) fn write(plain: &Path, header: &Header, out: &Path) -> Result<()> {
    let json = json!({ "at_ms": header.at_ms, "files": header.files }).to_string();
    let len = u32::try_from(json.len()).map_err(|_| Error::BadBackup("backup_broken"))?;
    let io = |e| Error::io(out, e);
    let mut f = File::create(out).map_err(io)?;
    f.write_all(&SKIPPABLE).map_err(io)?;
    f.write_all(&len.to_le_bytes()).map_err(io)?;
    f.write_all(json.as_bytes()).map_err(io)?;
    let mut src = File::open(plain).map_err(|e| Error::io(plain, e))?;
    zstd::stream::copy_encode(&mut src, &mut f, LEVEL).map_err(io)?;
    f.sync_all().map_err(io)
}

/// The header of a compressed backup; `None` if the file is not one.
pub(crate) fn read_header(path: &Path) -> Result<Option<Header>> {
    let io = |e| Error::io(path, e);
    let mut f = File::open(path).map_err(io)?;
    let mut start = [0u8; 8];
    if f.read_exact(&mut start).is_err() || start[..4] != SKIPPABLE {
        return Ok(None);
    }
    let len = u32::from_le_bytes([start[4], start[5], start[6], start[7]]) as usize;
    if len > HEADER_MAX {
        return Ok(None);
    }
    let mut json = vec![0u8; len];
    f.read_exact(&mut json).map_err(io)?;
    let Ok(v) = serde_json::from_slice::<Value>(&json) else {
        return Ok(None);
    };
    let files = v["files"].as_array().map(|a| {
        a.iter()
            .filter_map(|n| n.as_str().map(str::to_owned))
            .collect::<Vec<_>>()
    });
    let (Some(at_ms), Some(files)) = (v["at_ms"].as_i64(), files) else {
        return Ok(None);
    };
    if !files.iter().all(|n| file_name_ok(n)) {
        return Err(Error::BadBackup("backup_broken"));
    }
    Ok(Some(Header { at_ms, files }))
}

/// Decompress the backup `path` into the plain database file `to`.
pub(crate) fn unpack(path: &Path, to: &Path) -> Result<()> {
    let src = File::open(path).map_err(|e| Error::io(path, e))?;
    let mut out = File::create(to).map_err(|e| Error::io(to, e))?;
    // a damaged stream is a broken backup, not a failure of this computer
    zstd::stream::copy_decode(src, &mut out).map_err(|_| Error::BadBackup("backup_broken"))?;
    out.sync_all().map_err(|e| Error::io(to, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_dir;

    #[test]
    fn the_header_is_read_without_the_data_and_the_data_comes_back_whole() {
        let dir = temp_dir("packed");
        let plain = dir.join("plain");
        let body: Vec<u8> = (0..200_000u32)
            .flat_map(|i| (i % 251).to_le_bytes())
            .collect();
        std::fs::write(&plain, &body).unwrap();
        let header = Header {
            at_ms: 1234,
            files: vec!["ab12".into(), "cd34".into()],
        };
        let packed = dir.join("p.db.zst");
        write(&plain, &header, &packed).unwrap();
        assert!(is_packed(&packed));
        assert!(!is_packed(&plain));
        assert!(std::fs::metadata(&packed).unwrap().len() < body.len() as u64 / 3);
        assert_eq!(read_header(&packed).unwrap(), Some(header));
        let back = dir.join("back");
        unpack(&packed, &back).unwrap();
        assert_eq!(std::fs::read(&back).unwrap(), body);
    }

    #[test]
    fn a_plain_file_a_cut_off_file_and_bad_names_are_told_apart() {
        let dir = temp_dir("packed-bad");
        let plain = dir.join("plain");
        std::fs::write(&plain, b"SQLite format 3\0 and more").unwrap();
        assert_eq!(read_header(&plain).unwrap(), None);
        let header = Header {
            at_ms: 1,
            files: vec!["ab".into()],
        };
        let packed = dir.join("p");
        write(&plain, &header, &packed).unwrap();
        let bytes = std::fs::read(&packed).unwrap();
        // cut in the middle of the data: it unpacks to an error, never to half a database
        std::fs::write(dir.join("cut"), &bytes[..bytes.len() - 6]).unwrap();
        assert!(unpack(&dir.join("cut"), &dir.join("out")).is_err());
        // a name that points elsewhere is refused
        let evil = Header {
            at_ms: 1,
            files: vec!["../x".into()],
        };
        write(&plain, &evil, &dir.join("evil")).unwrap();
        assert!(read_header(&dir.join("evil")).is_err());
    }
}
