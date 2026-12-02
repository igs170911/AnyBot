//! Files given to a Bot with a message, and which models cannot see pictures.

use std::path::PathBuf;

use rusqlite::{OptionalExtension, params};

use crate::Db;
use crate::error::{Error, Result};
use crate::settings::now_ms;

/// What is known about a stored file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    /// Random name of the file in the data folder (lowercase hex).
    pub id: String,
    /// The name the person's file had.
    pub name: String,
    /// Size in bytes.
    pub bytes: u64,
    /// Media type; `application/octet-stream` unless it is a picture.
    pub mime: String,
    /// Whether it is a picture a model can look at.
    pub image: bool,
}

/// The picture type of `data` by its first bytes, if it is one the models
/// take (PNG, JPEG, GIF, WebP). The file's name is not trusted.
pub fn image_mime(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        Some("image/png")
    } else if data.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if data.len() > 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

impl Db {
    fn files_dir(&self) -> PathBuf {
        self.path()
            .parent()
            .map_or_else(|| PathBuf::from("files"), |p| p.join("files"))
    }

    /// Keep `data` under `<data>/files/<sha256>` (once, however often the
    /// same content is attached) and remember its row under `a.id`.
    pub async fn add_attachment(&self, a: Attachment, data: Vec<u8>) -> Result<()> {
        if a.id.is_empty() || !a.id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::BadAttachment);
        }
        let dir = self.files_dir();
        let sha = crate::files::sha_hex(&data);
        self.write(move |conn| {
            std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
            let taken: Option<i64> = conn
                .query_row("SELECT 1 FROM attachments WHERE id = ?1", [&a.id], |r| {
                    r.get(0)
                })
                .optional()?;
            if taken.is_some() {
                return Err(Error::BadAttachment);
            }
            let file = dir.join(&sha);
            let fresh = !file.exists();
            if fresh {
                // written under a temporary name and renamed when whole, so a
                // write that stops midway never stands in for the file
                let tmp = dir.join(format!("{}{}", crate::files::TEMP_PREFIX, a.id));
                let put = std::fs::write(&tmp, &data)
                    .and_then(|()| std::fs::rename(&tmp, &file))
                    .map_err(|e| Error::io(&file, e));
                if let Err(e) = put {
                    let _ = std::fs::remove_file(&tmp);
                    return Err(e);
                }
            }
            let row = conn.execute(
                "INSERT INTO attachments (id, name, bytes, mime, image, created_ms, sha256, blob)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
                params![a.id, a.name, a.bytes, a.mime, a.image, now_ms(), sha],
            );
            if row.is_err() && fresh {
                let _ = std::fs::remove_file(&file);
            }
            row?;
            Ok(())
        })
        .await
    }

    /// Where the bytes of an attachment are: `files/<sha256>`, or
    /// `files/<id>` for one stored before contents were shared.
    pub async fn attachment_file(&self, id: &str) -> Result<Option<PathBuf>> {
        let (id, dir) = (id.to_owned(), self.files_dir());
        self.read(move |conn| {
            let blob: Option<String> = conn
                .query_row(
                    "SELECT CASE WHEN blob = '' THEN id ELSE blob END FROM attachments WHERE id = ?1",
                    [id],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(blob.map(|b| dir.join(b)))
        })
        .await
    }

    /// The row of a stored file.
    pub async fn get_attachment(&self, id: &str) -> Result<Option<Attachment>> {
        let id = id.to_owned();
        self.read(move |conn| {
            Ok(conn
                .query_row(
                    "SELECT id, name, bytes, mime, image FROM attachments WHERE id = ?1",
                    [id],
                    |r| {
                        Ok(Attachment {
                            id: r.get(0)?,
                            name: r.get(1)?,
                            bytes: r.get(2)?,
                            mime: r.get(3)?,
                            image: r.get(4)?,
                        })
                    },
                )
                .optional()?)
        })
        .await
    }

    /// The bytes of a stored file; `None` if there is no such row or the
    /// file is gone.
    pub async fn read_attachment(&self, id: &str) -> Result<Option<Vec<u8>>> {
        let Some(file) = self.attachment_file(id).await? else {
            return Ok(None);
        };
        self.read(move |_| Ok(std::fs::read(&file).ok())).await
    }

    /// Remember that the model refused pictures.
    pub async fn mark_no_vision(&self, provider_id: i64, model: &str) -> Result<()> {
        let model = model.to_owned();
        self.write(move |conn| {
            conn.execute(
                "INSERT OR IGNORE INTO model_no_vision (provider_id, model, at_ms)
                 VALUES (?1, ?2, ?3)",
                params![provider_id, model, now_ms()],
            )?;
            Ok(())
        })
        .await
    }

    /// Whether the model is known not to take pictures.
    pub async fn is_no_vision(&self, provider_id: i64, model: &str) -> Result<bool> {
        let model = model.to_owned();
        self.read(move |conn| {
            Ok(conn
                .query_row(
                    "SELECT 1 FROM model_no_vision WHERE provider_id = ?1 AND model = ?2",
                    params![provider_id, model],
                    |_| Ok(()),
                )
                .optional()?
                .is_some())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_dir;

    #[tokio::test]
    async fn upload_stores_by_content_hash_and_row() {
        let dir = temp_dir("attach-store");
        let db = Db::open(&dir).unwrap();
        let a = Attachment {
            id: "ab12".into(),
            name: "我的 報告.txt".into(),
            bytes: 5,
            mime: "application/octet-stream".into(),
            image: false,
        };
        db.add_attachment(a.clone(), b"hello".to_vec())
            .await
            .unwrap();
        assert_eq!(db.get_attachment("ab12").await.unwrap(), Some(a));
        assert_eq!(
            db.read_attachment("ab12").await.unwrap(),
            Some(b"hello".to_vec())
        );
        // the file on disk is named by its content, never the original name
        let sha = crate::files::sha_hex(b"hello");
        assert!(dir.join("files").join(&sha).exists());
        assert!(!dir.join("files/ab12").exists());
        assert!(!dir.join("files/我的 報告.txt").exists());
        assert!(db.read_attachment("nope").await.unwrap().is_none());
        let bad = Attachment {
            id: "../x".into(),
            ..db.get_attachment("ab12").await.unwrap().unwrap()
        };
        assert!(db.add_attachment(bad, vec![]).await.is_err());
    }

    #[tokio::test]
    async fn the_same_content_is_kept_once_and_old_rows_still_read() {
        let dir = temp_dir("attach-dedupe");
        let db = Db::open(&dir).unwrap();
        let a = |id: &str| Attachment {
            id: id.into(),
            name: "a.txt".into(),
            bytes: 4,
            mime: "text/plain".into(),
            image: false,
        };
        db.add_attachment(a("aa"), b"same".to_vec()).await.unwrap();
        db.add_attachment(a("bb"), b"same".to_vec()).await.unwrap();
        assert_eq!(std::fs::read_dir(dir.join("files")).unwrap().count(), 1);
        assert_eq!(
            db.read_attachment("bb").await.unwrap(),
            Some(b"same".to_vec())
        );
        assert!(db.add_attachment(a("aa"), b"other".to_vec()).await.is_err());
        // a row from before (blob '') reads files/<id>
        std::fs::write(dir.join("files/cc"), b"old").unwrap();
        db.write(|conn| {
            conn.execute(
                "INSERT INTO attachments (id, name, bytes, mime, image, created_ms)
                 VALUES ('cc', 'o.txt', 3, 'text/plain', 0, 0)",
                [],
            )?;
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(
            db.read_attachment("cc").await.unwrap(),
            Some(b"old".to_vec())
        );
        assert_eq!(
            db.attachment_file("cc").await.unwrap(),
            Some(dir.join("files/cc"))
        );
    }

    #[tokio::test]
    async fn no_vision_is_remembered_per_model() {
        let db = Db::open(&temp_dir("attach-vision")).unwrap();
        assert!(!db.is_no_vision(1, "m").await.unwrap());
        db.mark_no_vision(1, "m").await.unwrap();
        db.mark_no_vision(1, "m").await.unwrap();
        assert!(db.is_no_vision(1, "m").await.unwrap());
        assert!(!db.is_no_vision(1, "other").await.unwrap());
        assert!(!db.is_no_vision(2, "m").await.unwrap());
    }

    #[test]
    fn pictures_are_known_by_their_first_bytes() {
        assert_eq!(
            image_mime(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0]),
            Some("image/png")
        );
        assert_eq!(image_mime(&[0xff, 0xd8, 0xff, 0xe0]), Some("image/jpeg"));
        assert_eq!(image_mime(b"GIF89a.."), Some("image/gif"));
        assert_eq!(image_mime(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(image_mime(b"<svg></svg>"), None);
    }
}
