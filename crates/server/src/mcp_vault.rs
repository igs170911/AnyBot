//! Opens the secrets of an MCP server's setup with the vault, for the MCP client (which must not know the server).

use anybot_mcp::Secrets;
use anybot_store::{Db, Vault};
use anybot_tools::BoxFuture;

/// The vault, as the MCP client sees it.
pub(crate) struct VaultSecrets(Vault);

impl VaultSecrets {
    pub(crate) fn new(vault: Vault) -> Self {
        Self(vault)
    }
}

impl Secrets for VaultSecrets {
    fn reveal<'a>(&'a self, db: &'a Db, id: i64) -> BoxFuture<'a, Option<String>> {
        Box::pin(async move { self.0.reveal_for_request(db, id).await.ok().flatten() })
    }

    fn keep<'a>(&'a self, db: &'a Db, id: i64, value: String) -> BoxFuture<'a, bool> {
        Box::pin(async move {
            let kept = self.0.renew_mcp_sign_in(db, id, &value).await;
            kept.unwrap_or(false)
        })
    }
}

#[cfg(test)]
mod tests {
    use anybot_store::FileSource;
    use std::sync::Arc;

    use super::*;

    #[tokio::test]
    async fn a_stored_secret_is_opened_and_a_missing_one_is_none() {
        let dir = anybot_store::scratch::dir("server-tests", "mcp-vault");
        let db = Db::open(&dir).unwrap();
        let vault = Vault::new(Arc::new(FileSource::new(&dir)));
        let id = vault.put(&db, "mcp token", "tok-123").await.unwrap();
        let secrets = VaultSecrets::new(vault);
        assert_eq!(secrets.reveal(&db, id).await.as_deref(), Some("tok-123"));
        assert_eq!(secrets.reveal(&db, id + 50).await, None);
        // only a sign-in is renewed: another secret keeps its value
        assert!(!secrets.keep(&db, id, "stolen".into()).await);
        assert_eq!(secrets.reveal(&db, id).await.as_deref(), Some("tok-123"));
    }
}
