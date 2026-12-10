//! The bulky event bodies nothing searches (a step's whole prompt) are kept
//! compressed in the file; every reader gets the text back unchanged.

use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use rusqlite::types::{FromSqlError, ToSqlOutput, Type, ValueRef};
use rusqlite::{Connection, ToSql, params};

use crate::error::Result;

/// Kinds stored compressed: no query looks inside their body.
const KINDS: &[&str] = &["step.prompt"];
/// A shorter body stays as text: there is little to gain.
pub(crate) const MIN: usize = 1024;
/// First byte of a compressed body: how it was compressed.
const DEFLATE: u8 = 1;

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

fn deflate(body: &str) -> Option<Vec<u8>> {
    let mut z = DeflateEncoder::new(vec![DEFLATE], Compression::default());
    z.write_all(body.as_bytes()).ok()?;
    z.finish().ok()
}

/// How the body of an event of `kind` is stored.
pub(crate) fn stored<'a>(kind: &str, body: &'a str) -> Stored<'a> {
    if body.len() < MIN || !KINDS.contains(&kind) {
        return Stored::Text(body);
    }
    deflate(body).map_or(Stored::Text(body), Stored::Packed)
}

fn bad(e: impl std::error::Error + Send + Sync + 'static) -> FromSqlError {
    FromSqlError::Other(Box::new(e))
}

/// The text of a body column, compressed or not.
pub(crate) fn text(v: ValueRef<'_>) -> std::result::Result<String, FromSqlError> {
    match v {
        ValueRef::Text(t) => Ok(std::str::from_utf8(t).map_err(bad)?.to_owned()),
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

/// Compress up to `limit` bodies written before compression existed.
pub(crate) fn pack_old(c: &mut Connection, limit: i64) -> Result<usize> {
    let min = i64::try_from(MIN).unwrap_or(i64::MAX);
    let mut n = 0;
    for kind in KINDS {
        let rows: Vec<(i64, String)> = {
            let mut st = c.prepare_cached(
                "SELECT seq, body FROM events
                 WHERE kind = ?1 AND typeof(body) = 'text' AND length(body) >= ?2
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
            }
        }
        tx.commit()?;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn short_bodies_and_searched_kinds_stay_text() {
        let long = "x".repeat(MIN * 4);
        assert!(matches!(stored("step.prompt", "{}"), Stored::Text(_)));
        assert!(matches!(stored("tool.finished", &long), Stored::Text(_)));
        assert!(matches!(stored("chat.user", &long), Stored::Text(_)));
    }

    #[test]
    fn an_unknown_blob_is_an_error_not_garbage() {
        assert!(text(ValueRef::Blob(&[9, 1, 2])).is_err());
        assert!(text(ValueRef::Blob(&[DEFLATE, 0xff, 0xff])).is_err());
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
