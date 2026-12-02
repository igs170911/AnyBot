//! Building a client for a model service: time limits, key, address.

use anybot_provider::{AcpPool, Backoff, ErrorKind, ProviderError, Service, Timeouts};
use anybot_store::{Db, Provider, Vault, ViewCtx};

use super::agent;
use crate::error::ApiError;
use crate::state::AppState;

/// The time limits from the settings.
pub async fn timeouts(state: &AppState) -> Result<Timeouts, ApiError> {
    Ok(timeouts_of(state.db()).await?)
}

/// The time limits from the settings in `db`.
pub async fn timeouts_of(db: &Db) -> Result<Timeouts, anybot_store::Error> {
    let mut values = Vec::new();
    for key in [
        anybot_provider::CONNECT_KEY,
        anybot_provider::FIRST_TOKEN_KEY,
        anybot_provider::IDLE_KEY,
    ] {
        let (v, _) = db.get_setting(key, ViewCtx::default()).await?;
        values.push((key, v));
    }
    Ok(Timeouts::from_lookup(|k| {
        values
            .iter()
            .find(|(key, _)| *key == k)
            .map(|(_, v)| v.clone())
    }))
}

/// A client for the service at `base_url`, sending `key` (if any) to that
/// address only.
pub async fn client(
    state: &AppState,
    protocol: &str,
    base_url: &str,
    key: Option<String>,
) -> Result<Service, ProviderError> {
    let t = timeouts(state)
        .await
        .map_err(|_| ProviderError::new(ErrorKind::Other))?;
    Service::new(protocol, base_url, key, t, state.backoff())
}

/// A client for a saved service, with its key decrypted just for this call.
pub async fn saved_client(state: &AppState, p: &Provider) -> Result<Service, ProviderError> {
    saved_client_of(state.db(), state.vault(), state.backoff(), state.acp(), p).await
}

/// [`saved_client`] without the whole state.
pub async fn saved_client_of(
    db: &Db,
    vault: &Vault,
    backoff: Backoff,
    acp: &AcpPool,
    p: &Provider,
) -> Result<Service, ProviderError> {
    if p.mode == "agent" {
        return agent::client(db, acp, p).await.map(Service::Acp);
    }
    let key = match p.key_secret_id {
        Some(id) => vault
            .reveal_for_request(db, id)
            .await
            .map_err(|e| ProviderError {
                kind: ErrorKind::AuthInvalid,
                message: e.to_string(),
            })?,
        None => None,
    };
    let t = timeouts_of(db)
        .await
        .map_err(|_| ProviderError::new(ErrorKind::Other))?;
    Service::new(&p.protocol, &p.base_url, key, t, backoff)
}
