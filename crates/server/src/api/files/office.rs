//! Office files (pptx, odp, odt, doc, ppt, rtf) for the preview: a PDF made by LibreOffice when this machine has it, their text otherwise.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use anybot_store::{Db, FileRow, ViewCtx};
use axum::Json;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use super::content::serve;
use super::office_text;
use crate::error::ApiError;

/// Longest a conversion may take.
const CONVERT_TIMEOUT: Duration = Duration::from_secs(90);
/// Programs looked for, best first.
const NAMES: &[&str] = &["soffice", "libreoffice"];
/// Where they usually are; no environment variable is read.
const DIRS: &[&str] = &[
    "/usr/bin",
    "/usr/local/bin",
    "/bin",
    "/snap/bin",
    "/opt/homebrew/bin",
    "/usr/lib/libreoffice/program",
    "/opt/libreoffice/program",
    "/Applications/LibreOffice.app/Contents/MacOS",
];

/// One conversion at a time: LibreOffice is heavy and the cache must not be written twice.
static BUSY: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Extensions this handles (Word `.docx` is drawn by the browser itself).
pub fn is_office(name: &str) -> bool {
    matches!(
        ext(name).as_str(),
        "pptx" | "ppt" | "odp" | "odt" | "doc" | "rtf"
    )
}

fn ext(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default()
}

fn is_program(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// The first LibreOffice in `dirs`.
pub fn find_in(dirs: &[PathBuf]) -> Option<PathBuf> {
    NAMES
        .iter()
        .flat_map(|n| dirs.iter().map(move |d| d.join(n)))
        .find(|p| is_program(p))
}

/// The converter to run: the one named in the setting, `off` for none, else LibreOffice if found.
pub async fn converter(db: &Db) -> Option<PathBuf> {
    let (v, _) = db
        .get_setting("files.office_command", ViewCtx::default())
        .await
        .ok()?;
    let set = v.as_str().unwrap_or("").trim().to_owned();
    match set.as_str() {
        "off" => None,
        "" => {
            let dirs: Vec<PathBuf> = DIRS.iter().map(PathBuf::from).collect();
            tokio::task::spawn_blocking(move || find_in(&dirs))
                .await
                .ok()
                .flatten()
        }
        path => Some(PathBuf::from(path)),
    }
}

fn cache_dir(db: &Db) -> PathBuf {
    db.path()
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("cache")
        .join("office")
}

/// Where the PDF of a file with this SHA-256 is kept.
fn cached(db: &Db, f: &FileRow) -> PathBuf {
    cache_dir(db).join(format!("{}.pdf", f.sha256))
}

/// Run `cmd` to turn `src` (named for its type) into `dest`; false when it did not make one.
async fn run(cmd: &Path, src: &Path, kind: &str, dest: &Path) -> bool {
    let Some(dir) = dest.parent() else {
        return false;
    };
    let work = dir.join(format!(
        "work-{}-{}",
        std::process::id(),
        dest.file_stem().and_then(|s| s.to_str()).unwrap_or("x")
    ));
    let _ = tokio::fs::remove_dir_all(&work).await;
    let input = work.join(format!("doc.{kind}"));
    let made = async {
        tokio::fs::create_dir_all(work.join("out")).await.ok()?;
        tokio::fs::copy(src, &input).await.ok()?;
        let mut c = tokio::process::Command::new(cmd);
        c.env_clear()
            .env("HOME", &work)
            .args(["--headless", "--norestore", "--nologo", "--nodefault"])
            .arg(format!(
                "-env:UserInstallation=file://{}/profile",
                work.display()
            ))
            .args(["--convert-to", "pdf", "--outdir"])
            .arg(work.join("out"))
            .arg(&input)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let mut child = c.spawn().ok()?;
        let status = tokio::time::timeout(CONVERT_TIMEOUT, child.wait())
            .await
            .ok()?;
        status.ok()?.success().then_some(())?;
        tokio::fs::rename(work.join("out").join("doc.pdf"), dest)
            .await
            .ok()
    }
    .await;
    let _ = tokio::fs::remove_dir_all(&work).await;
    made.is_some()
}

/// The PDF of this file: from the cache, or made now. False when there is none.
async fn pdf_ready(db: &Db, f: &FileRow, cmd: &Path) -> bool {
    let dest = cached(db, f);
    if dest.is_file() {
        return true;
    }
    let _one = BUSY.lock().await;
    if dest.is_file() {
        return true;
    }
    if tokio::fs::create_dir_all(cache_dir(db)).await.is_err() {
        return false;
    }
    run(cmd, &db.file_path(f), &ext(&f.name), &dest).await
}

/// `?office=pdf`: the converted PDF, if one was made; `?office=1`: how to show the file.
pub async fn answer(db: &Db, f: &FileRow, data: Vec<u8>, pdf: bool) -> Result<Response, ApiError> {
    if pdf {
        let bytes = tokio::fs::read(cached(db, f))
            .await
            .map_err(|_| ApiError::missing("not_found_file"))?;
        return Ok(serve(bytes, "preview.pdf", "application/pdf", false));
    }
    let cmd = converter(db).await;
    let reason = match &cmd {
        None => "no_converter",
        Some(c) if pdf_ready(db, f, c).await => {
            return Ok(Json(json!({ "pdf": true })).into_response());
        }
        Some(_) => "failed",
    };
    let kind = ext(&f.name);
    let slides = tokio::task::spawn_blocking(move || office_text::slides(&data, &kind))
        .await
        .map_err(|_| ApiError::internal())?;
    Ok(Json(json!({ "pdf": false, "reason": reason, "slides": slides })).into_response())
}

#[cfg(test)]
#[path = "office_tests.rs"]
mod tests;
