//! The names and sizes inside a zip, listed without unpacking anything.

use std::io::Cursor;

use axum::Json;
use axum::response::{IntoResponse, Response};
use serde_json::json;
use zip::ZipArchive;

use crate::error::ApiError;

/// Most entries listed.
const MAX_ENTRIES: usize = 1000;

/// The JSON body: `entries` (name, size, folder) up to a limit, and the `total` count.
pub fn list(data: &[u8]) -> Result<serde_json::Value, ApiError> {
    let mut zip =
        ZipArchive::new(Cursor::new(data)).map_err(|_| ApiError::bad("archive_unreadable"))?;
    let total = zip.len();
    let mut entries = Vec::new();
    let mut size_sum = 0u64;
    for i in 0..total {
        let Ok(f) = zip.by_index_raw(i) else { continue };
        size_sum = size_sum.saturating_add(f.size());
        if entries.len() < MAX_ENTRIES {
            entries.push(json!({ "name": f.name().map(|n| n.into_owned()).unwrap_or_default(), "size": f.size(), "dir": f.is_dir() }));
        }
    }
    Ok(json!({ "entries": entries, "total": total, "size": size_sum, "max": MAX_ENTRIES }))
}

/// Read off the async threads: a big archive has a long index.
pub async fn answer(data: Vec<u8>) -> Result<Response, ApiError> {
    let body = tokio::task::spawn_blocking(move || list(&data))
        .await
        .map_err(|_| ApiError::internal())??;
    Ok(Json(body).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_of(names: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        let mut w = zip::ZipWriter::new(&mut out);
        let opt = zip::write::SimpleFileOptions::default();
        for (n, b) in names {
            w.start_file(*n, opt).unwrap();
            w.write_all(b).unwrap();
        }
        w.finish().unwrap();
        out.into_inner()
    }

    #[test]
    fn lists_names_and_sizes_without_unpacking() {
        let z = zip_of(&[("a.txt", b"hello"), ("dir/b.bin", &[0u8; 300])]);
        let v = list(&z).unwrap();
        assert_eq!(v["total"], 2);
        assert_eq!(v["entries"][0]["name"], "a.txt");
        assert_eq!(v["entries"][0]["size"], 5);
        assert_eq!(v["entries"][1]["size"], 300);
        assert_eq!(v["size"], 305);
    }

    #[test]
    fn a_long_archive_is_cut_and_says_how_many_there_are() {
        let names: Vec<String> = (0..MAX_ENTRIES + 5).map(|i| format!("f{i}")).collect();
        let items: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &b"x"[..])).collect();
        let v = list(&zip_of(&items)).unwrap();
        assert_eq!(v["entries"].as_array().unwrap().len(), MAX_ENTRIES);
        assert_eq!(v["total"], MAX_ENTRIES + 5);
    }

    #[test]
    fn something_that_is_not_a_zip_is_an_error() {
        assert!(list(b"plain text").is_err());
    }
}
