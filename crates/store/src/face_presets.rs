//! 我的風格: faces a person saved to reuse on other Bots, kept on the server for every device.

use rusqlite::params;

use crate::Db;
use crate::error::Result;
use crate::settings::now_ms;

/// A saved face.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacePreset {
    /// Row id.
    pub id: i64,
    /// What the person calls it.
    pub name: String,
    /// The face as validated JSON text.
    pub face_json: String,
    /// Creation time, milliseconds since the Unix epoch.
    pub created_ms: i64,
}

impl Db {
    /// All saved faces, oldest first.
    pub async fn list_face_presets(&self) -> Result<Vec<FacePreset>> {
        self.read(|c| {
            let mut st =
                c.prepare("SELECT id, name, face_json, created_ms FROM face_presets ORDER BY id")?;
            let rows = st.query_map([], |r| {
                Ok(FacePreset {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    face_json: r.get(2)?,
                    created_ms: r.get(3)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }

    /// Save a face (the caller has validated `face_json`).
    pub async fn create_face_preset(&self, name: &str, face_json: &str) -> Result<FacePreset> {
        let (name, face_json) = (name.to_owned(), face_json.to_owned());
        self.write(move |c| {
            let created_ms = now_ms();
            c.execute(
                "INSERT INTO face_presets (name, face_json, created_ms) VALUES (?1, ?2, ?3)",
                params![name, face_json, created_ms],
            )?;
            Ok(FacePreset {
                id: c.last_insert_rowid(),
                name,
                face_json,
                created_ms,
            })
        })
        .await
    }

    /// Delete one. Returns whether it existed.
    pub async fn delete_face_preset(&self, id: i64) -> Result<bool> {
        self.write(move |c| Ok(c.execute("DELETE FROM face_presets WHERE id = ?1", [id])? > 0))
            .await
    }
}

#[cfg(test)]
mod tests {
    use crate::Db;
    use crate::test_support::temp_dir;

    #[tokio::test]
    async fn presets_are_kept_in_order_and_deleted() {
        let dir = temp_dir("face-presets");
        let db = Db::open(&dir).unwrap();
        let a = db
            .create_face_preset("甲", "{\"shape\":\"cat\"}")
            .await
            .unwrap();
        let b = db
            .create_face_preset("乙", "{\"shape\":\"gem\"}")
            .await
            .unwrap();
        assert_ne!(a.id, b.id);
        drop(db);
        let db = Db::open(&dir).unwrap();
        let names: Vec<String> = db
            .list_face_presets()
            .await
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(names, ["甲", "乙"]);
        assert!(db.delete_face_preset(a.id).await.unwrap());
        assert!(!db.delete_face_preset(a.id).await.unwrap());
        assert_eq!(db.list_face_presets().await.unwrap().len(), 1);
    }
}
