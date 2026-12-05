//! A workflow's webhook password (wiki 18 FR-wf-4): one per workflow, made by the server.

use rusqlite::{OptionalExtension, params};

use crate::settings::now_ms;
use crate::{Db, Result};

impl Db {
    /// The webhook password of workflow `flow`, if one was made.
    pub async fn flow_hook_token(&self, flow: i64) -> Result<Option<String>> {
        self.read(move |c| {
            Ok(c.query_row(
                "SELECT token FROM flow_hooks WHERE flow_id = ?1",
                [flow],
                |r| r.get(0),
            )
            .optional()?)
        })
        .await
    }

    /// Keep `token` as workflow `flow`'s webhook password; the one before stops working.
    pub async fn set_flow_hook_token(&self, flow: i64, token: &str) -> Result<()> {
        let token = token.to_owned();
        self.write(move |c| {
            c.execute(
                "INSERT INTO flow_hooks (flow_id, token, created_ms) VALUES (?1, ?2, ?3)
                 ON CONFLICT (flow_id) DO UPDATE SET token = ?2, created_ms = ?3",
                params![flow, token, now_ms()],
            )?;
            Ok(())
        })
        .await
    }

    /// Keep `token` unless workflow `flow` already has one; the one kept.
    pub async fn ensure_flow_hook_token(&self, flow: i64, token: &str) -> Result<String> {
        let token = token.to_owned();
        self.write(move |c| {
            c.execute(
                "INSERT OR IGNORE INTO flow_hooks (flow_id, token, created_ms) VALUES (?1, ?2, ?3)",
                params![flow, token, now_ms()],
            )?;
            Ok(c.query_row(
                "SELECT token FROM flow_hooks WHERE flow_id = ?1",
                [flow],
                |r| r.get(0),
            )?)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use crate::Db;
    use crate::test_support::temp_dir;

    // FR-wf-4
    #[tokio::test]
    async fn a_password_is_made_once_and_a_new_one_replaces_it() {
        let db = Db::open(&temp_dir("flow-hooks")).unwrap();
        assert_eq!(db.flow_hook_token(7).await.unwrap(), None);
        assert_eq!(
            db.ensure_flow_hook_token(7, "a".repeat(32).as_str())
                .await
                .unwrap(),
            "a".repeat(32)
        );
        assert_eq!(
            db.ensure_flow_hook_token(7, "b").await.unwrap(),
            "a".repeat(32)
        );
        db.set_flow_hook_token(7, "c").await.unwrap();
        assert_eq!(db.flow_hook_token(7).await.unwrap().as_deref(), Some("c"));
        assert_eq!(db.flow_hook_token(8).await.unwrap(), None);
    }
}
