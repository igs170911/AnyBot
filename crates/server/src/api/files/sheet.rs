//! A workbook (xlsx, xls, ods) as JSON for the table preview: sheet names and the top left corner of one sheet.

use std::io::Cursor;

use axum::Json;
use axum::response::{IntoResponse, Response};
use calamine::{Data, Reader, open_workbook_auto_from_rs};
use serde_json::json;

use crate::error::ApiError;

/// Most rows of one sheet sent.
pub const MAX_ROWS: usize = 500;
/// Most columns of one sheet sent.
pub const MAX_COLS: usize = 50;
/// Most characters of one cell sent.
const MAX_CELL: usize = 500;

/// Whether a media type or file name is a workbook this reads.
pub fn is_workbook(mime: &str, name: &str) -> bool {
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e).to_lowercase();
    mime.starts_with("application/vnd.openxmlformats-officedocument.spreadsheetml")
        || mime == "application/vnd.ms-excel"
        || matches!(ext.as_str(), "xlsx" | "xls" | "ods")
}

fn cell(d: &Data) -> String {
    let s = match d {
        Data::Empty => String::new(),
        Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{f:.0}"),
        other => other.to_string(),
    };
    s.chars().take(MAX_CELL).collect()
}

/// The JSON body for sheet number `sheet` (0 when out of range).
pub fn read(data: Vec<u8>, sheet: usize) -> Result<serde_json::Value, ApiError> {
    let bad = || ApiError::bad("table_unreadable");
    let mut book = open_workbook_auto_from_rs(Cursor::new(data)).map_err(|_| bad())?;
    let names = book.sheet_names();
    let at = if sheet < names.len() { sheet } else { 0 };
    let Some(name) = names.get(at) else {
        return Ok(
            json!({ "sheets": names, "sheet": 0, "rows": [], "total_rows": 0, "total_cols": 0 }),
        );
    };
    let range = book.worksheet_range(name).map_err(|_| bad())?;
    let (total_rows, total_cols) = range.get_size();
    let rows: Vec<Vec<String>> = range
        .rows()
        .take(MAX_ROWS)
        .map(|r| r.iter().take(MAX_COLS).map(cell).collect())
        .collect();
    Ok(json!({
        "sheets": names, "sheet": at, "rows": rows,
        "total_rows": total_rows, "total_cols": total_cols,
        "max_rows": MAX_ROWS, "max_cols": MAX_COLS,
    }))
}

/// Parse off the async threads: a big workbook takes a while.
pub async fn answer(data: Vec<u8>, sheet: usize) -> Result<Response, ApiError> {
    let body = tokio::task::spawn_blocking(move || read(data, sheet))
        .await
        .map_err(|_| ApiError::internal())??;
    Ok(Json(body).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOK: &[u8] = include_bytes!("../../../tests/fixtures/book.xlsx");

    #[test]
    fn reads_two_sheets_and_numbers() {
        let a = read(BOOK.to_vec(), 0).unwrap();
        assert_eq!(a["sheets"], json!(["Sales", "Notes"]));
        assert_eq!(a["rows"][0], json!(["item", "qty"]));
        assert_eq!(a["rows"][1], json!(["apple", "3"]));
        let b = read(BOOK.to_vec(), 1).unwrap();
        assert_eq!(b["sheet"], 1);
        assert_eq!(b["rows"][0], json!(["hello"]));
        // out of range falls back to the first sheet
        assert_eq!(read(BOOK.to_vec(), 9).unwrap()["sheet"], 0);
    }

    #[test]
    fn big_sheets_are_capped_and_say_so() {
        let big = include_bytes!("../../../tests/fixtures/big.xlsx");
        let v = read(big.to_vec(), 0).unwrap();
        assert_eq!(v["rows"].as_array().unwrap().len(), MAX_ROWS);
        assert_eq!(v["rows"][0].as_array().unwrap().len(), MAX_COLS);
        assert_eq!(v["total_rows"], 700);
        assert_eq!(v["total_cols"], 60);
    }

    #[test]
    fn garbage_is_an_error_and_names_are_recognised() {
        assert!(read(b"not a workbook".to_vec(), 0).is_err());
        assert!(is_workbook("application/octet-stream", "A.XLSX"));
        assert!(!is_workbook("text/csv", "a.csv"));
    }
}
