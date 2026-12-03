//! Pairs of notes the user chose to keep both of, so tidying does not suggest merging them again (FR-mem-34).

use rusqlite::params;

use crate::Db;
use crate::error::Result;
use crate::settings::now_ms;

impl Db {
    /// Remember that the user keeps both notes of the pair (any order); the pair is stored in `memory_cursors` under `kept:<small id>:<large id>` because it is the same kind of small "already handled" mark.
    pub async fn memory_keep_pair(&self, a: i64, b: i64) -> Result<()> {
        let name = format!("kept:{}:{}", a.min(b), a.max(b));
        self.write(move |c| {
            c.execute(
                "INSERT INTO memory_cursors (name, seq, updated_ms) VALUES (?1, 1, ?2)
                 ON CONFLICT (name) DO UPDATE SET updated_ms = ?2",
                params![name, now_ms()],
            )?;
            Ok(())
        })
        .await
    }

    /// The pairs kept with [`Db::memory_keep_pair`], smaller id first.
    pub async fn memory_kept_pairs(&self) -> Result<Vec<(i64, i64)>> {
        self.read(|c| {
            let mut st = c.prepare("SELECT name FROM memory_cursors WHERE name LIKE 'kept:%'")?;
            let names = st.query_map([], |r| r.get::<_, String>(0))?;
            let mut out = Vec::new();
            for name in names {
                let name = name?;
                let Some((a, b)) = name.strip_prefix("kept:").and_then(|n| n.split_once(':'))
                else {
                    continue;
                };
                if let (Ok(a), Ok(b)) = (a.parse(), b.parse()) {
                    out.push((a, b));
                }
            }
            Ok(out)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use crate::Db;

    #[tokio::test]
    async fn a_kept_pair_is_remembered_in_either_order_and_does_not_look_like_a_cursor() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/memory-tests")
            .join(format!("pairs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open(&dir).unwrap();
        db.memory_keep_pair(9, 4).await.unwrap();
        db.memory_keep_pair(4, 9).await.unwrap();
        assert_eq!(db.memory_kept_pairs().await.unwrap(), vec![(4, 9)]);
        assert_eq!(db.memory_cursor("curate:1").await.unwrap(), 0);
    }
}
