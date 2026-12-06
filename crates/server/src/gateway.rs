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

impl SavedServices {
    /// `text` with every stored secret masked; unchanged if the vault is locked
    /// (then there is nothing it could have leaked).
    async fn redact(&self, text: &str) -> String {
        match self.vault.redactor(&self.db).await {
            Ok(r) => r.redact(text),
            Err(_) => text.to_owned(),
        }
    }

    /// The events of a call with secrets masked out of error messages.
    async fn filtered(&self, mut rx: mpsc::Receiver<Event>) -> mpsc::Receiver<Event> {
        let Ok(redactor) = self.vault.redactor(&self.db).await else {
            return rx;
        };
        if redactor.is_empty() {
            return rx;
        }
        let (tx, out) = mpsc::channel(64);
        tokio::spawn(async move {
            while let Some(mut ev) = rx.recv().await {
                if let Event::Error { message, .. } = &mut ev {
                    *message = redactor.redact(message);
                }
                if tx.send(ev).await.is_err() {
                    break;
                }
            }
        });
        out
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
                    message: anybot_core::coded("service_gone", &[]),
                })?;
            let client =
                match saved_client_of(&self.db, &self.vault, self.backoff, &self.acp, &provider)
                    .await
                {
                    Ok(c) => c,
                    Err(mut e) => {
                        e.message = self.redact(&e.message).await;
                        return Err(e);
                    }
                };
            Ok(self.filtered(client.chat(&req)).await)
        })
    }
}

#[cfg(test)]
mod tests {
    use anybot_store::{Kind, NewSecret};

    use super::*;
    use crate::test_support::{temp_db, vault_of};

    // FR-sec-4
    #[tokio::test]
    async fn error_messages_never_carry_a_stored_secret() {
        let db = temp_db("gateway-redact");
        let vault = vault_of(&db);
        let new = NewSecret {
            kind: Kind::ServiceKey,
            name: "我的金鑰".into(),
            env_name: None,
            hint: String::new(),
            bots: vec![],
            value: "sk-live-abcdef123456".into(),
        };
        vault.add_secret(&db, new).await.unwrap();
        let svc = SavedServices::new(db, vault, Backoff::default(), AcpPool::default());
        let (tx, rx) = mpsc::channel(4);
        let err = ProviderError {
            kind: ErrorKind::AuthInvalid,
            message: "401 bad key sk-live-abcdef123456".into(),
        };
        tx.send(Event::error(err)).await.unwrap();
        drop(tx);
        let mut out = svc.filtered(rx).await;
        let Some(Event::Error { message, .. }) = out.recv().await else {
            panic!("no error event");
        };
        assert_eq!(message, "401 bad key ●●●（秘密：我的金鑰）");
        assert_eq!(
            svc.redact("x sk-live-abcdef123456").await,
            "x ●●●（秘密：我的金鑰）"
        );
    }

    #[tokio::test]
    async fn a_service_that_is_gone_is_unreachable_with_a_code_the_page_can_translate() {
        let db = temp_db("gateway-gone");
        let vault = vault_of(&db);
        let svc = SavedServices::new(db, vault, Backoff::default(), AcpPool::default());
        let err = svc.chat(4242, Request::ask("m", "hi")).await.unwrap_err();
        assert_eq!(err.kind, ErrorKind::Unreachable);
        assert!(err.message.contains("service_gone"), "{}", err.message);
    }

    #[tokio::test]
    async fn without_any_secret_the_events_pass_through_untouched() {
        let db = temp_db("gateway-nosecret");
        let vault = vault_of(&db);
        let svc = SavedServices::new(db, vault, Backoff::default(), AcpPool::default());
        let (tx, rx) = mpsc::channel(4);
        let err = ProviderError {
            kind: ErrorKind::Other,
            message: "plain".into(),
        };
        tx.send(Event::error(err)).await.unwrap();
        drop(tx);
        let mut out = svc.filtered(rx).await;
        let Some(Event::Error { message, .. }) = out.recv().await else {
            panic!("no error event");
        };
        assert_eq!(message, "plain");
        assert_eq!(svc.redact("plain").await, "plain");
    }
}
