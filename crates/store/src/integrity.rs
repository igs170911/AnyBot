//! The database checks itself (FR-set-28 「資料庫檢查」): SQLite's own
//! `integrity_check` over every table and index.

use crate::Db;
use crate::error::Result;

/// How many problem lines are kept; SQLite can list thousands.
const MAX_LINES: usize = 10;

impl Db {
    /// The problems SQLite finds, at most `MAX_LINES` of them; empty when all is well.
    pub async fn integrity_check(&self) -> Result<Vec<String>> {
        self.read(move |conn| {
            let mut stmt = conn.prepare("PRAGMA integrity_check")?;
            let lines = stmt
                .query_map([], |r| r.get::<_, String>(0))?
                .take(MAX_LINES)
                .collect::<std::result::Result<Vec<_>, _>>()?;
            Ok(if lines == ["ok"] { Vec::new() } else { lines })
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use crate::Db;
    use crate::test_support::temp_dir;

    // FR-set-28
    #[tokio::test]
    async fn a_healthy_database_reports_no_problems() {
        let db = Db::open(&temp_dir("integrity-ok")).unwrap();
        assert_eq!(db.integrity_check().await.unwrap(), Vec::<String>::new());
    }
}
