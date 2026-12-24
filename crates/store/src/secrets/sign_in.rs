//! The tokens of an MCP server's sign-in: kept when the person signs in, replaced each time they are renewed.

use rusqlite::{OptionalExtension, params};
use serde_json::Value;

use super::{Vault, insert_in, seal};
use crate::Db;
use crate::error::Result;
use crate::settings::now_ms;

/// The tokens in the text of a sign-in (nothing in any other secret): each is hidden by itself too.
pub(super) fn tokens(plain: &str) -> impl Iterator<Item = String> + use<> {
    let all: Value = serde_json::from_str(plain).unwrap_or_default();
    ["access_token", "refresh_token"]
        .into_iter()
        .filter_map(move |k| all["token_response"][k].as_str().map(str::to_owned))
}

impl Vault {
    /// Keep `plaintext` as the sign-in of MCP server `server`, in place of the one before.
    /// `false` when there is no such server.
    pub async fn set_mcp_sign_in(
        &self,
        db: &Db,
        server: i64,
        name: &str,
        plaintext: &str,
    ) -> Result<bool> {
        let key = self.master(db, true).await?;
        let (name, plaintext) = (name.to_owned(), plaintext.to_owned());
        let out = db
            .write(move |conn| {
                let tx = conn.transaction()?;
                let sql = "SELECT sign_in_secret FROM mcp_servers WHERE id = ?1";
                let old: Option<Option<i64>> =
                    tx.query_row(sql, [server], |r| r.get(0)).optional()?;
                let Some(old) = old else {
                    return Ok(false);
                };
                // first the new one: an old connection still renewing must not find its number taken over
                let id = insert_in(&tx, &key, &name, &plaintext)?;
                tx.execute("DELETE FROM secrets WHERE id = ?1", [old])?;
                tx.execute(
                    "UPDATE mcp_servers SET sign_in_secret = ?1 WHERE id = ?2",
                    params![id, server],
                )?;
                tx.commit()?;
                Ok(true)
            })
            .await;
        self.forget_redactor().await;
        out
    }

    /// The renewed tokens of the sign-in kept as secret `id`; `false` (and nothing kept) when no
    /// server is signed in with it any more.
    pub async fn renew_mcp_sign_in(&self, db: &Db, id: i64, plaintext: &str) -> Result<bool> {
        let key = self.master(db, false).await?;
        let plaintext = plaintext.to_owned();
        let out = db
            .write(move |c| {
                let (nonce, ct) = seal(&key, id, &plaintext)?;
                let sql = "UPDATE secrets SET nonce = ?1, ciphertext = ?2, updated_ms = ?3 \
                           WHERE id = ?4 AND id IN (SELECT sign_in_secret FROM mcp_servers)";
                Ok(c.execute(sql, params![nonce, ct, now_ms(), id])? > 0)
            })
            .await;
        self.forget_redactor().await;
        out
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use super::*;
    use crate::{FileSource, McpPatch, NewMcp};

    async fn server(name: &str) -> (Db, Vault, i64) {
        let dir = crate::test_support::temp_dir(name);
        let db = Db::open(&dir).unwrap();
        let vault = Vault::new(Arc::new(FileSource::new(&dir)));
        let new = NewMcp {
            name: "notes".into(),
            transport: "http".into(),
            command: String::new(),
            args: Vec::new(),
            env: json!({}),
            url: "https://a.example/mcp".into(),
            headers: json!({}),
            enabled: true,
        };
        let id = db.add_mcp_server(new).await.unwrap().id;
        (db, vault, id)
    }

    async fn secret(db: &Db, id: i64) -> Option<i64> {
        db.get_mcp_server(id).await.unwrap().unwrap().sign_in
    }

    #[tokio::test]
    async fn signing_in_again_replaces_the_tokens_and_a_renewal_keeps_their_place() {
        let (db, vault, id) = server("sign-in-again").await;
        assert!(vault.set_mcp_sign_in(&db, id, "n", "one").await.unwrap());
        let first = secret(&db, id).await.unwrap();
        assert!(vault.renew_mcp_sign_in(&db, first, "two").await.unwrap());
        let read = vault.reveal_for_request(&db, first).await.unwrap();
        assert_eq!(read.as_deref(), Some("two"));
        assert!(vault.set_mcp_sign_in(&db, id, "n", "three").await.unwrap());
        let next = secret(&db, id).await.unwrap();
        assert_ne!(first, next);
        assert!(!vault.renew_mcp_sign_in(&db, first, "late").await.unwrap());
        assert!(!vault.set_mcp_sign_in(&db, 99, "n", "x").await.unwrap());
    }

    #[tokio::test]
    async fn a_token_is_hidden_wherever_it_shows_up() {
        let (db, vault, id) = server("sign-in-hidden").await;
        let kept =
            json!({"token_response": {"access_token": "tok-aaaa", "refresh_token": "tok-bbbb"}});
        vault
            .set_mcp_sign_in(&db, id, "n", &kept.to_string())
            .await
            .unwrap();
        let hide = vault.redactor(&db).await.unwrap();
        let out = hide.redact("it said tok-aaaa and tok-bbbb");
        assert!(!out.contains("tok-"), "{out}");
    }

    // INV-mcp-2: another address, or none, and the tokens are gone
    #[tokio::test]
    async fn the_tokens_go_when_the_address_changes_or_the_server_is_deleted() {
        let (db, vault, id) = server("sign-in-moved").await;
        vault.set_mcp_sign_in(&db, id, "n", "tok").await.unwrap();
        let kept = secret(&db, id).await.unwrap();
        let to = |url: &str| McpPatch {
            url: Some(url.to_owned()),
            ..McpPatch::default()
        };
        db.update_mcp_server(id, to("https://a.example/mcp"))
            .await
            .unwrap();
        assert_eq!(secret(&db, id).await, Some(kept));
        db.update_mcp_server(id, to("https://b.example/mcp"))
            .await
            .unwrap();
        assert_eq!(secret(&db, id).await, None);
        assert_eq!(vault.reveal_for_request(&db, kept).await.unwrap(), None);
        vault.set_mcp_sign_in(&db, id, "n", "tok").await.unwrap();
        let kept = secret(&db, id).await.unwrap();
        assert!(db.delete_mcp_server(id).await.unwrap());
        assert_eq!(vault.reveal_for_request(&db, kept).await.unwrap(), None);
    }
}
