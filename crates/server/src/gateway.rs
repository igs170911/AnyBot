//! The agent's way to reach the model services saved in the database.

use std::future::Future;
use std::pin::Pin;

use anybot_agent::Gateway;
use anybot_provider::{AcpPool, Backoff, ErrorKind, Event, ProviderError, Request};
use anybot_store::{Db, Vault};
use tokio::sync::mpsc;

use crate::api::saved_client_of;

/// Calls the saved services, decrypting each key just for the call.
#[derive(Debug)]
pub struct SavedServices {
    db: Db,
    vault: Vault,
    backoff: Backoff,
    acp: AcpPool,
}

impl SavedServices {
    pub fn new(db: Db, vault: Vault, backoff: Backoff, acp: AcpPool) -> Self {
        Self {
            db,
            vault,
            backoff,
            acp,
        }
    }
}

impl Gateway for SavedServices {
    fn chat(
        &self,
        provider_id: i64,
        req: Request,
    ) -> Pin<Box<dyn Future<Output = Result<mpsc::Receiver<Event>, ProviderError>> + Send + '_>>
    {
        Box::pin(async move {
            let provider = self
                .db
                .get_provider(provider_id)
                .await
                .map_err(|_| ProviderError::new(ErrorKind::Other))?
                .ok_or_else(|| ProviderError {
                    kind: ErrorKind::Unreachable,
                    message: "這個服務已經不存在".into(),
                })?;
            let client =
                saved_client_of(&self.db, &self.vault, self.backoff, &self.acp, &provider).await?;
            Ok(client.chat(&req))
        })
    }
}
