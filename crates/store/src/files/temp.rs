//! Files made only to be looked at (screenshots): kept [`TEMP_KEEP`], then
//! removed with their rows so they never fill the disk (M4-13).

use std::time::Duration;

use rusqlite::{OptionalExtension, params};

use super::{FileRow, NewFile};
use crate::Db;
use crate::error::Result;
use crate::settings::now_ms;

/// How long a temporary file is kept after it was made.
pub const TEMP_KEEP: Duration = Duration::from_secs(7 * 24 * 3600);

impl Db {
    /// [`Db::import_file`] for a file that is only made to be looked at: it
    /// is marked temporary and [`Db::sweep_temp_files`] removes it later.
    pub async fn import_temp_file(
        &self,
        src: std::path::PathBuf,
        f: NewFile,
        remove_src: bool,
    ) -> Result<FileRow> {
        self.import_with(src, f, remove_src, true).await
    }

    /// Remove the temporary files older than `keep`: rows, views and bytes
    /// (bytes shared with a file that stays are left). Returns how many rows.
    pub async fn sweep_temp_files(&self, keep: Duration) -> Result<usize> {
        let dir = self.files_folder();
        let before = now_ms() - i64::try_from(keep.as_millis()).unwrap_or(i64::MAX);
        self.write(move |conn| {
            let mut stmt =
                conn.prepare("SELECT id, blob FROM files WHERE temp = 1 AND created_ms < ?1")?;
            let rows = stmt
                .query_map([before], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            drop(stmt);
            for (id, blob) in &rows {
                drop_file(conn, &dir, id, blob)?;
            }
            Ok(rows.len())
        })
        .await
    }

    /// Remove one file: its row, views and bytes (bytes shared with another
    /// file or an attachment stay). Taking an import back uses it. `false` if
    /// there is no such file.
    pub async fn delete_file(&self, id: &str) -> Result<bool> {
        let dir = self.files_folder();
        let id = id.to_owned();
        self.write(move |conn| {
            let blob: Option<String> = conn
                .query_row("SELECT blob FROM files WHERE id = ?1", [&id], |r| r.get(0))
                .optional()?;
            let Some(blob) = blob else { return Ok(false) };
            drop_file(conn, &dir, &id, &blob)?;
            Ok(true)
        })
        .await
    }
}

fn drop_file(
    conn: &rusqlite::Connection,
    dir: &std::path::Path,
    id: &str,
    blob: &str,
) -> Result<()> {
    conn.execute("DELETE FROM file_views WHERE file_id = ?1", [id])?;
    conn.execute("DELETE FROM files WHERE id = ?1", [id])?;
    let used: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM attachments WHERE blob = ?1 OR id = ?1
             UNION SELECT 1 FROM files WHERE blob = ?1 LIMIT 1",
            params![blob],
            |r| r.get(0),
        )
        .optional()?;
    if used.is_none() {
        let _ = std::fs::remove_file(dir.join(blob));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::test_support::temp_dir;
    use crate::{Db, NewFile};

    use super::TEMP_KEEP;

    fn new(name: &str) -> NewFile {
        NewFile {
            name: name.into(),
            bot_id: 1,
            thread_id: Some(7),
            machine: "host".into(),
        }
    }

    // FR-scr-1
    #[tokio::test]
    async fn old_temporary_files_go_and_everything_else_stays() {
        let dir = temp_dir("files-temp");
        let db = Db::open(&dir).unwrap();
        let w = |n: &str, d: &[u8]| {
            let p = dir.join(n);
            std::fs::write(&p, d).unwrap();
            p
        };
        let shot = db
            .import_temp_file(w("a", b"shot-a"), new("screen-1-shot.png"), true)
            .await
            .unwrap();
        let fresh = db
            .import_temp_file(w("b", b"shot-b"), new("screen-2-shot.png"), true)
            .await
            .unwrap();
        let made = db
            .import_file(w("c", b"report"), new("report.txt"), true)
            .await
            .unwrap();
        // the same bytes also sent as a real file: the bytes must stay
        let shared = db
            .import_temp_file(w("d", b"same"), new("screen-3-shot.png"), true)
            .await
            .unwrap();
        let kept = db
            .import_file(w("e", b"same"), new("same.txt"), true)
            .await
            .unwrap();
        assert_eq!(shared.blob, kept.blob);
        // sending the same bytes on purpose makes the screenshot an ordinary file
        assert!(db.get_file(&shared.id).await.unwrap().is_some());
        db.write(move |c| {
            c.execute(
                "UPDATE files SET created_ms = created_ms - ?1 WHERE name IN ('screen-1-shot.png', 'screen-3-shot.png', 'report.txt')",
                [8 * 24 * 3_600_000_i64],
            )?;
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(db.sweep_temp_files(TEMP_KEEP).await.unwrap(), 1);
        assert!(db.get_file(&shot.id).await.unwrap().is_none());
        assert!(!db.file_path(&shot).exists());
        assert!(
            db.get_file(&shared.id).await.unwrap().is_some(),
            "sent on purpose"
        );
        assert!(db.file_path(&kept).exists(), "shared bytes stay");
        assert!(db.get_file(&fresh.id).await.unwrap().is_some());
        assert!(db.file_path(&fresh).exists());
        assert!(db.get_file(&made.id).await.unwrap().is_some());
        assert!(db.file_path(&made).exists());
    }

    #[tokio::test]
    async fn delete_file_takes_the_row_and_unshared_bytes() {
        let dir = temp_dir("files-delete");
        let db = Db::open(&dir).unwrap();
        let p = dir.join("x");
        std::fs::write(&p, b"page").unwrap();
        let f = db.import_file(p, new("page.md"), true).await.unwrap();
        assert!(db.delete_file(&f.id).await.unwrap());
        assert!(db.get_file(&f.id).await.unwrap().is_none());
        assert!(!db.file_path(&f).exists());
        assert!(!db.delete_file(&f.id).await.unwrap());
    }
}
