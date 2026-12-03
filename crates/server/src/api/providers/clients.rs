//! Building a client for a model service: key, address, the fixed time limits.

use anybot_provider::{AcpPool, Backoff, ErrorKind, ProviderError, Service, Timeouts};
use anybot_store::{Db, Provider, Vault};

use super::agent;
use crate::state::AppState;

/// A client for the service at `base_url`, sending `key` (if any) to that
/// address only.
pub async fn client(
    state: &AppState,
    protocol: &str,
    base_url: &str,
    key: Option<String>,
) -> Result<Service, ProviderError> {
    Service::new(
        protocol,
        base_url,
        key,
        Timeouts::default(),
        state.backoff(),
    )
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
        return agent::client(db, acp, p).map(Service::Acp);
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
    Service::new(&p.protocol, &p.base_url, key, Timeouts::default(), backoff)
}
