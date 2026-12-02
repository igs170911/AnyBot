//! A folder as a zip file (entries stored without compression), no outside crate.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Table of the CRC-32 used by zip.
fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    for (i, slot) in t.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 == 1 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *slot = c;
    }
    t
}

fn crc_of(table: &[u32; 256], mut crc: u32, data: &[u8]) -> u32 {
    for b in data {
        crc = table[((crc ^ u32::from(*b)) & 0xff) as usize] ^ (crc >> 8);
    }
    crc
}

/// Every file under `root` (links are not followed), with its size, sorted.
pub fn walk(root: &Path) -> io::Result<Vec<(PathBuf, u64)>> {
    let mut out = Vec::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for e in std::fs::read_dir(&dir)? {
            let e = e?;
            let kind = e.file_type()?;
            if kind.is_dir() {
                todo.push(e.path());
            } else if kind.is_file() {
                out.push((e.path(), e.metadata()?.len()));
            }
        }
    }
    out.sort();
    Ok(out)
}

struct Entry {
    name: String,
    crc: u32,
    size: u32,
    offset: u32,
}

fn le16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn le32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// Write `files` (under `root`, named relative to `root`'s parent so the
/// folder's own name is the top) into a zip at `dest`.
pub fn write_zip(root: &Path, files: &[(PathBuf, u64)], dest: &Path) -> io::Result<()> {
    let table = crc_table();
    let base = root.parent().unwrap_or_else(|| Path::new(""));
    let mut out = std::io::BufWriter::new(std::fs::File::create(dest)?);
    let mut entries: Vec<Entry> = Vec::new();
    let mut at: u64 = 0;
    for (path, _) in files {
        let data = std::fs::read(path)?;
        let name = path
            .strip_prefix(base)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        let crc = !crc_of(&table, !0, &data);
        let size = u32::try_from(data.len()).map_err(|_| io::Error::other("file too big"))?;
        let offset = u32::try_from(at).map_err(|_| io::Error::other("zip too big"))?;
        let mut head = Vec::new();
        le32(&mut head, 0x0403_4b50);
        le16(&mut head, 20);
        le16(&mut head, 0x0800); // names are UTF-8
        le16(&mut head, 0); // stored
        le16(&mut head, 0);
        le16(&mut head, 0x0021); // 1980-01-01
        le32(&mut head, crc);
        le32(&mut head, size);
        le32(&mut head, size);
        le16(&mut head, u16::try_from(name.len()).unwrap_or(u16::MAX));
        le16(&mut head, 0);
        head.extend_from_slice(name.as_bytes());
        out.write_all(&head)?;
        out.write_all(&data)?;
        at += head.len() as u64 + data.len() as u64;
        entries.push(Entry {
            name,
            crc,
            size,
            offset,
        });
    }
    let dir_start = u32::try_from(at).map_err(|_| io::Error::other("zip too big"))?;
    let mut dir = Vec::new();
    for e in &entries {
        le32(&mut dir, 0x0201_4b50);
        le16(&mut dir, 20);
        le16(&mut dir, 20);
        le16(&mut dir, 0x0800);
        le16(&mut dir, 0);
        le16(&mut dir, 0);
        le16(&mut dir, 0x0021);
        le32(&mut dir, e.crc);
        le32(&mut dir, e.size);
        le32(&mut dir, e.size);
        le16(&mut dir, u16::try_from(e.name.len()).unwrap_or(u16::MAX));
        for _ in 0..4 {
            le16(&mut dir, 0);
        }
        le32(&mut dir, 0);
        le32(&mut dir, e.offset);
        dir.extend_from_slice(e.name.as_bytes());
    }
    let count = u16::try_from(entries.len()).unwrap_or(u16::MAX);
    let dir_len = u32::try_from(dir.len()).unwrap_or(0);
    le32(&mut dir, 0x0605_4b50);
    le16(&mut dir, 0);
    le16(&mut dir, 0);
    le16(&mut dir, count);
    le16(&mut dir, count);
    le32(&mut dir, dir_len);
    le32(&mut dir, dir_start);
    le16(&mut dir, 0);
    out.write_all(&dir)?;
    out.flush()?;
    Ok(())
}

/// Read the whole of a stored zip back, for tests: `(name, bytes)`.
#[cfg(test)]
pub fn read_stored(path: &Path) -> io::Result<Vec<(String, Vec<u8>)>> {
    use std::io::Read;
    let mut data = Vec::new();
    std::fs::File::open(path)?.read_to_end(&mut data)?;
    let u16at = |i: usize| usize::from(u16::from_le_bytes([data[i], data[i + 1]]));
    let u32at =
        |i: usize| u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
    let mut out = Vec::new();
    let mut i = 0;
    while u32at(i) == 0x0403_4b50 {
        let (size, name_len, extra) = (u32at(i + 18), u16at(i + 26), u16at(i + 28));
        let name = String::from_utf8_lossy(&data[i + 30..i + 30 + name_len]).into_owned();
        let start = i + 30 + name_len + extra;
        out.push((name, data[start..start + size].to_vec()));
        i = start + size;
    }
    Ok(out)
}
