//! The connection to a server at an address: its headers, and the sign-in the person made.

use std::collections::HashMap;

use anybot_store::Db;
use rmcp::service::{ClientInitializeError, RunningService, ServiceError};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::auth::AuthClient;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::{RoleClient, ServiceExt};

use super::{CONNECT, Slot, Watcher, connect_error};
use crate::error::{Error, Result};
use crate::secrets::resolve;
use crate::sign_in::{Keeper, signed_in};

/// Whether the server wants the person to sign in (first, or again).
fn wants_sign_in(e: ClientInitializeError) -> bool {
    match e {
        ClientInitializeError::TransportError { error, .. } => {
            ServiceError::TransportSend(error).is_authorization_required()
        }
        ClientInitializeError::LegacyFallbackFailed { fallback, .. } => wants_sign_in(*fallback),
        _ => false,
    }
}

fn start_error(e: ClientInitializeError) -> Error {
    let why = connect_error(&e);
    if wants_sign_in(e) { Error::SignIn } else { why }
}

impl Slot {
    pub(super) async fn start_http(
        &self,
        db: &Db,
        watcher: Watcher,
    ) -> Result<RunningService<RoleClient, Watcher>> {
        let url = self.row.url.trim();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(Error::BadConfig("no address".into()));
        }
        let mut headers = HashMap::new();
        for (name, value) in resolve(self.secrets.as_ref(), db, &self.row.headers).await? {
            let name = http::HeaderName::from_bytes(name.as_bytes())
                .map_err(|e| Error::BadConfig(e.to_string()))?;
            let value =
                http::HeaderValue::from_str(&value).map_err(|e| Error::BadConfig(e.to_string()))?;
            headers.insert(name, value);
        }
        let config = StreamableHttpClientTransportConfig::with_uri(url).custom_headers(headers);
        let started = async {
            let Some(id) = self.row.sign_in else {
                let plain = StreamableHttpClientTransport::from_config(config);
                return watcher.serve(plain).await.map_err(start_error);
            };
            let keeper = Keeper {
                secrets: self.secrets.clone(),
                db: db.clone(),
                id,
            };
            let manager = signed_in(url, keeper).await?;
            // no redirects: the token goes to this address and no other
            let client = reqwest::Client::builder()
                .pool_max_idle_per_host(0)
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(connect_error)?;
            let client = AuthClient::new(client, manager);
            let signed = StreamableHttpClientTransport::with_client(client, config);
            watcher.serve(signed).await.map_err(start_error)
        };
        tokio::time::timeout(CONNECT, started)
            .await
            .map_err(|_| Error::Timeout)?
    }
}
