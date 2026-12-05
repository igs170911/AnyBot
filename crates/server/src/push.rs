//! Web Push: encrypted messages to a device's browser even when AnyBot is closed.

mod crypto;
mod flow;
mod notify;
mod presence;
mod send;

#[cfg(test)]
mod tests;

use anybot_store::{Db, Vault};

#[cfg(test)]
pub(crate) use notify::first_line as first_line_for_tests;
pub(crate) use notify::run;
#[cfg(test)]
pub(crate) use notify::{Notice, notify};
pub(crate) use presence::Presence;
pub(crate) use send::{Outcome, Pusher, valid_endpoint};

#[cfg(test)]
pub(crate) use crypto::b64;
pub(crate) use crypto::unb64;

/// The server's VAPID key pair.
#[derive(Debug, Clone)]
pub(crate) struct Vapid {
    /// PKCS#8 of the private key (sealed in the vault, never leaves the server).
    pub secret: String,
    /// Public key, base64url: what browsers subscribe with.
    pub public: String,
}

/// Why a push step failed.
#[derive(Debug, thiserror::Error)]
pub(crate) enum PushError {
    #[error(transparent)]
    Store(#[from] anybot_store::Error),
    #[error(transparent)]
    Crypto(#[from] crypto::CryptoError),
}

/// The VAPID key pair; made and sealed on first use.
pub(crate) async fn vapid(db: &Db, vault: &Vault) -> Result<Vapid, PushError> {
    loop {
        if let Some((public, id)) = db.get_vapid().await?
            && let Some(secret) = vault.reveal_for_request(db, id).await?
        {
            return Ok(Vapid { secret, public });
        }
        let (secret, public) = crypto::new_vapid()?;
        let id = vault.put(db, "push-vapid", &secret).await?;
        if db.put_vapid(&public, id).await? {
            return Ok(Vapid { secret, public });
        }
    }
}
