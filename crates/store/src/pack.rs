//! The bulky event bodies (a step's whole prompt, a tool's whole result) are kept
//! compressed in the file, and so are the files of `blobs/`; every reader gets the
//! text back unchanged. What searches inside such a body does it through the SQL
//! function `unpack_body`, which gives the text of a body whichever way it is stored.

use std::io::Read;

use flate2::read::DeflateDecoder;
use rusqlite::functions::FunctionFlags;
use rusqlite::types::{FromSqlError, ToSqlOutput, Type, ValueRef};
use rusqlite::{Connection, ToSql, params};

use crate::error::Result;

/// Kinds stored compressed, and the size from which: a shorter body stays as text, there is
/// little to gain. Queries that look inside such a body use `unpack_body`.
/// (The index `events_unpacked`, migration 0081, has these sizes too, in bytes.)
const KINDS: &[(&str, usize)] = &[("step.prompt", 1024), ("tool.finished", 4096)];
/// A result cut short by the upkeep stays as text: it is not looked at again and again.
const CUT: &str = r#""trimmed":true"#;
/// First bytes of a file of `blobs/` that is stored compressed.
const FILE_MAGIC: &[u8; 4] = b"ABZ1";
/// First byte of a compressed body: how it was compressed. Bodies of the first kind (deflate)
/// are only read now; what is written is zstd, which unpacks several times faster.
const DEFLATE: u8 = 1;
const ZSTD: u8 = 2;
/// zstd's level: bodies are packed on the writer, so a quick one.
const LEVEL: i32 = 3;

/// A body as it goes into the file.
pub(crate) enum Stored<'a> {
    /// As it is.
    Text(&'a str),
    /// Compressed, behind the byte that says how.
    Packed(Vec<u8>),
}

impl ToSql for Stored<'_> {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(match self {
            Self::Text(s) => ToSqlOutput::Borrowed(ValueRef::Text(s.as_bytes())),
            Self::Packed(b) => ToSqlOutput::Borrowed(ValueRef::Blob(b)),
        })
    }
}

fn zstd_pack(body: &str) -> Option<Vec<u8>> {
    let mut out = vec![ZSTD];
    zstd::stream::copy_encode(body.as_bytes(), &mut out, LEVEL).ok()?;
    Some(out)
}

/// How the body of an event of `kind` is stored.
pub(crate) fn stored<'a>(kind: &str, body: &'a str) -> Stored<'a> {
    let wanted = KINDS.iter().find(|(k, _)| *k == kind).map(|(_, min)| *min);
    if wanted.is_none_or(|min| body.len() < min) || body.contains(CUT) {
        return Stored::Text(body);
    }
    zstd_pack(body).map_or(Stored::Text(body), Stored::Packed)
}

fn bad(e: impl std::error::Error + Send + Sync + 'static) -> FromSqlError {
    FromSqlError::Other(Box::new(e))
}

/// The text of a body column, compressed or not.
pub(crate) fn text(v: ValueRef<'_>) -> std::result::Result<String, FromSqlError> {
    match v {
        ValueRef::Text(t) => Ok(std::str::from_utf8(t).map_err(bad)?.to_owned()),
        ValueRef::Blob([ZSTD, rest @ ..]) => {
            String::from_utf8(zstd::stream::decode_all(rest).map_err(bad)?).map_err(bad)
        }
        ValueRef::Blob([DEFLATE, rest @ ..]) => {
            let mut out = String::new();
            DeflateDecoder::new(rest)
                .read_to_string(&mut out)
                .map_err(bad)?;
            Ok(out)
        }
        _ => Err(FromSqlError::InvalidType),
    }
}

/// The body column of a row, compressed or not.
pub(crate) fn column(r: &rusqlite::Row<'_>, at: usize) -> rusqlite::Result<String> {
    text(r.get_ref(at)?)
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(at, Type::Blob, Box::new(e)))
}

/// The SQL function `unpack_body(body)`: the text of a body column, compressed or not.
pub(crate) fn register(conn: &Connection) -> Result<()> {
    conn.create_scalar_function(
        "unpack_body",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        // one that cannot be read is NULL, so a single damaged row never fails a whole query
        |ctx| {
            Ok(match ctx.get_raw(0) {
                ValueRef::Null => None,
                v => text(v).ok(),
            })
        },
    )?;
    Ok(())
}

/// A file of `blobs/` as it goes to the disk: compressed, if that makes it smaller (or if its
/// own first bytes could be taken for a compressed file).
pub(crate) fn pack_file(plain: &[u8]) -> Option<Vec<u8>> {
    let mut out = FILE_MAGIC.to_vec();
    zstd::stream::copy_encode(plain, &mut out, LEVEL).ok()?;
    (out.len() < plain.len() || plain.starts_with(FILE_MAGIC)).then_some(out)
}

/// Whether the bytes of a file of `blobs/` are the compressed form.
pub(crate) fn is_packed_file(head: &[u8]) -> bool {
    head.starts_with(FILE_MAGIC)
}

/// The content of a file of `blobs/`, whichever way it was stored.
pub(crate) fn unpack_file(stored: Vec<u8>) -> Vec<u8> {
    let Some(rest) = stored.strip_prefix(FILE_MAGIC) else {
        return stored;
    };
    // not ours after all (a plain file that happens to start so), or damaged: as it is
    zstd::stream::decode_all(rest).unwrap_or(stored)
}

/// The text of the body of event `seq` when it is stored compressed, into the activity search's
/// index (migration 0075): its triggers only see a body kept as text.
pub(crate) fn index_packed(c: &Connection, seq: i64, body: &str) -> Result<()> {
    c.execute(
        &format!(
            "INSERT INTO event_search (rowid, body) SELECT seq, ?2 FROM events
             WHERE seq = ?1 AND thread_id IS NOT NULL AND kind NOT IN ({})
               AND typeof(body) = 'blob'",
            crate::search_index::NOT_SEARCHED
        ),
        params![seq, body],
    )?;
    Ok(())
}

/// Compress up to `limit` bodies written before compression existed.
pub(crate) fn pack_old(c: &mut Connection, limit: i64) -> Result<usize> {
    let mut n = 0;
    for (kind, min) in KINDS {
        let min = i64::try_from(*min).unwrap_or(i64::MAX);
        let rows: Vec<(i64, String)> = {
            let mut st = c.prepare_cached(
                // the condition of the index of what is still to compress (migration 0078), so
                // only those rows are read
                "SELECT seq, body FROM events INDEXED BY events_unpacked
                 WHERE kind = ?1 AND typeof(body) = 'text'
                   AND ((kind = 'step.prompt' AND length(CAST(body AS BLOB)) >= 1024)
                        OR (kind = 'tool.finished' AND length(CAST(body AS BLOB)) >= 4096))
                   AND length(CAST(body AS BLOB)) >= ?2
                 ORDER BY seq LIMIT ?3",
            )?;
            let found = st.query_map(params![kind, min, limit], |r| Ok((r.get(0)?, r.get(1)?)))?;
            found.collect::<rusqlite::Result<_>>()?
        };
        let tx = c.transaction()?;
        for (seq, body) in &rows {
            if let Stored::Packed(z) = stored(kind, body) {
                n += tx.execute(
                    "UPDATE events SET body = ?1 WHERE seq = ?2",
                    params![z, seq],
                )?;
                index_packed(&tx, *seq, body)?;
            }
        }
        tx.commit()?;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    /// A body as the first version stored it.
    fn deflate(body: &str) -> Vec<u8> {
        let mut z =
            flate2::write::DeflateEncoder::new(vec![DEFLATE], flate2::Compression::default());
        z.write_all(body.as_bytes()).unwrap();
        z.finish().unwrap()
    }

    #[test]
    fn bodies_stored_with_the_first_method_are_still_read() {
        let body = format!(r#"{{"text":"{}"}}"#, "old prompt ".repeat(500));
        assert_eq!(text(ValueRef::Blob(&deflate(&body))).unwrap(), body);
    }

    #[test]
    fn a_long_prompt_is_stored_smaller_and_reads_back_the_same() {
        let body = format!(r#"{{"messages":"{}"}}"#, "你好，這是提示詞。".repeat(400));
        let Stored::Packed(z) = stored("step.prompt", &body) else {
            panic!("not packed");
        };
        assert!(z.len() * 4 < body.len());
        assert_eq!(text(ValueRef::Blob(&z)).unwrap(), body);
    }

    #[test]
    fn short_bodies_and_other_kinds_stay_text() {
        let long = "x".repeat(8 * 1024);
        assert!(matches!(stored("step.prompt", "{}"), Stored::Text(_)));
        assert!(matches!(
            stored("tool.finished", &long[..2000]),
            Stored::Text(_)
        ));
        assert!(matches!(stored("tool.finished", &long), Stored::Packed(_)));
        assert!(matches!(stored("chat.user", &long), Stored::Text(_)));
        let cut = format!(r#"{{"text":"{long}","trimmed":true}}"#);
        assert!(
            matches!(stored("tool.finished", &cut), Stored::Text(_)),
            "already shortened"
        );
    }

    #[test]
    fn an_unknown_blob_is_an_error_not_garbage() {
        assert!(text(ValueRef::Blob(&[9, 1, 2])).is_err());
        assert!(text(ValueRef::Blob(&[DEFLATE, 0xff, 0xff])).is_err());
    }

    #[test]
    fn the_sql_function_gives_the_text_of_either_form() {
        let c = Connection::open_in_memory().unwrap();
        register(&c).unwrap();
        let body = format!(r#"{{"text":"{}"}}"#, "wörter ".repeat(1000));
        let Stored::Packed(z) = stored("tool.finished", &body) else {
            panic!("not packed");
        };
        let get = |v: &dyn ToSql| -> Option<String> {
            c.query_row("SELECT unpack_body(?1)", [v], |r| r.get(0))
                .unwrap()
        };
        assert_eq!(get(&z).as_deref(), Some(body.as_str()));
        assert_eq!(get(&"plain").as_deref(), Some("plain"));
        assert_eq!(get(&rusqlite::types::Null), None);
        // a blob that is not ours is NULL, not an error that stops the whole query
        assert_eq!(get(&vec![9u8, 1, 2]), None);
    }

    #[test]
    fn files_are_packed_only_when_that_helps_and_always_come_back_whole() {
        let text = "tool output ".repeat(1000).into_bytes();
        let z = pack_file(&text).unwrap();
        assert!(is_packed_file(&z) && z.len() * 5 < text.len());
        assert_eq!(unpack_file(z), text);
        assert!(pack_file(&[1, 2, 3]).is_none());
        let odd = b"ABZ1 plain but starting like a packed file".to_vec();
        assert_eq!(unpack_file(pack_file(&odd).unwrap()), odd);
        // a damaged packed file is given back as it is, never a panic
        assert_eq!(
            unpack_file(b"ABZ1\xff\xff\xff".to_vec()),
            b"ABZ1\xff\xff\xff"
        );
    }

    use proptest::prelude::*;

    proptest! {
        // INV-event-6: a body read back is the body written, whichever way it was stored
        // (text, or compressed), for any text.
        #[test]
        fn a_stored_body_reads_back_unchanged(
            body in prop_oneof![".{0,200}", "(.{1,30}){40,120}"], kind in prop::sample::select(vec!["step.prompt", "chat.user", "tool.finished"]),
        ) {
            let back = match stored(kind, &body) {
                Stored::Text(t) => t.to_owned(),
                Stored::Packed(z) => text(ValueRef::Blob(&z)).map_err(|e| TestCaseError::fail(e.to_string()))?,
            };
            prop_assert_eq!(back, body);
        }
    }
}
