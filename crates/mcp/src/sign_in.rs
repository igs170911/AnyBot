//! Signing in to an MCP server (OAuth 2.1 with PKCE, as the MCP specification says): the way there, the way
//! back, and the tokens kept and renewed through [`Secrets`].

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anybot_store::Db;
use async_trait::async_trait;
use reqwest::Url;
use rmcp::transport::auth::{
    AuthError, AuthorizationManager, AuthorizationRequest, AuthorizationSession,
    CredentialRefreshGuard, CredentialStore, InMemoryCredentialStore, StoredCredentials,
};

use crate::error::{Error, Result};
use crate::secrets::Secrets;

/// How long the person may take at the service's own page.
const PATIENCE: Duration = Duration::from_secs(15 * 60);
/// How long finding out how to sign in, or trading the code for tokens, may take.
const ANSWER: Duration = Duration::from_secs(40);
/// The name the service shows the person: who asks.
const CLIENT: &str = "AnyBot";

/// One renewal at a time: some services take back the whole sign-in when an old renewal token is used twice.
static TURN: LazyLock<Arc<tokio::sync::Mutex<()>>> = LazyLock::new(Arc::default);

fn failed(e: impl std::fmt::Display) -> Error {
    Error::SignInFailed(e.to_string())
}

/// What is being signed in to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// The server, when it is one the person has already.
    pub id: Option<i64>,
    /// The name for a new one.
    pub name: String,
    /// Its address.
    pub url: String,
}

struct Going {
    target: Target,
    session: Arc<AuthorizationSession>,
    tokens: InMemoryCredentialStore,
    since: Instant,
    /// The server that is signed in, once it is.
    server: Option<i64>,
}

/// The sign-ins on their way.
#[derive(Clone, Default)]
pub struct SignIns(Arc<Mutex<HashMap<String, Going>>>);

impl std::fmt::Debug for SignIns {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignIns").finish_non_exhaustive()
    }
}

/// `key` of the query of `url`.
fn query(url: &str, key: &str) -> Option<String> {
    let url = Url::parse(url).ok()?;
    url.query_pairs()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.into_owned())
}

impl SignIns {
    fn going(&self) -> std::sync::MutexGuard<'_, HashMap<String, Going>> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|_, g| g.since.elapsed() < PATIENCE);
        all
    }

    /// The service's page to open, and the key this sign-in is known by. The service sends the
    /// person back to `redirect`.
    pub async fn begin(&self, target: Target, redirect: &str) -> Result<(String, String)> {
        let tokens = InMemoryCredentialStore::new();
        let session = tokio::time::timeout(ANSWER, start(&target.url, redirect, tokens.clone()))
            .await
            .map_err(|_| Error::Timeout)??;
        let page = session.get_authorization_url().to_owned();
        let key = query(&page, "state").ok_or_else(|| failed("no state"))?;
        let going = Going {
            target,
            session: Arc::new(session),
            tokens,
            since: Instant::now(),
            server: None,
        };
        self.going().insert(key.clone(), going);
        Ok((page, key))
    }

    /// The person came back at `url`: what they signed in to, and the tokens to keep.
    pub async fn finish(&self, url: &str) -> Result<(String, Target, String)> {
        let key = query(url, "state").ok_or(Error::SignInLost)?;
        let found = self
            .going()
            .get(&key)
            .filter(|g| g.server.is_none())
            .map(|g| (g.target.clone(), g.session.clone(), g.tokens.clone()));
        let (target, session, tokens) = found.ok_or(Error::SignInLost)?;
        if let Some(why) = query(url, "error") {
            return Err(Error::SignInFailed(
                query(url, "error_description").unwrap_or(why),
            ));
        }
        tokio::time::timeout(ANSWER, session.handle_callback_url(url))
            .await
            .map_err(|_| Error::Timeout)?
            .map_err(failed)?;
        let kept = tokens.load().await.map_err(failed)?;
        let text = serde_json::to_string(&kept.ok_or_else(|| failed("no tokens"))?);
        Ok((key, target, text.map_err(failed)?))
    }

    /// The tokens of sign-in `key` were kept for `server`.
    pub fn landed(&self, key: &str, server: i64) {
        if let Some(g) = self.going().get_mut(key) {
            g.server = Some(server);
        }
    }

    /// Whether sign-in `key` is still known, and the server that is signed in once it is.
    pub fn server(&self, key: &str) -> Option<Option<i64>> {
        self.going().get(key).map(|g| g.server)
    }
}

async fn start(
    url: &str,
    redirect: &str,
    tokens: InMemoryCredentialStore,
) -> Result<AuthorizationSession> {
    let mut manager = AuthorizationManager::new(url).await.map_err(failed)?;
    manager.set_credential_store(tokens);
    let found = manager.resolve_metadata().await.map_err(failed)?;
    if !found.source.is_discovered() {
        return Err(Error::NoSignIn);
    }
    manager.set_metadata(found.metadata);
    let request = AuthorizationRequest::new(redirect)
        .with_client_name(CLIENT)
        .with_initial_scope_selection();
    AuthorizationSession::new(manager, request)
        .await
        .map_err(|(_, e)| failed(e))
}

/// The tokens of one server, in the vault.
pub(crate) struct Keeper {
    pub secrets: Arc<dyn Secrets>,
    pub db: Db,
    /// The secret they are.
    pub id: i64,
}

#[async_trait]
impl CredentialStore for Keeper {
    async fn load(&self) -> std::result::Result<Option<StoredCredentials>, AuthError> {
        let text = self.secrets.reveal(&self.db, self.id).await;
        Ok(text.and_then(|t| serde_json::from_str(&t).ok()))
    }

    async fn save(&self, tokens: StoredCredentials) -> std::result::Result<(), AuthError> {
        let text = serde_json::to_string(&tokens)
            .map_err(|e| AuthError::CredentialStoreError(e.to_string()))?;
        if self.secrets.keep(&self.db, self.id, text).await {
            Ok(())
        } else {
            Err(AuthError::CredentialStoreError("not kept".into()))
        }
    }

    async fn clear(&self) -> std::result::Result<(), AuthError> {
        self.secrets.keep(&self.db, self.id, String::new()).await;
        Ok(())
    }

    async fn acquire_refresh_guard(
        &self,
    ) -> std::result::Result<Option<CredentialRefreshGuard>, AuthError> {
        let guard = TURN.clone().lock_owned().await;
        Ok(Some(CredentialRefreshGuard::new(guard)))
    }
}

/// What adds the token to each request to `url` and renews it; [`Error::SignIn`] when there is none to use.
pub(crate) async fn signed_in(url: &str, keeper: Keeper) -> Result<AuthorizationManager> {
    let mut manager = AuthorizationManager::new(url)
        .await
        .map_err(|e| Error::Connect(e.to_string()))?;
    manager.set_credential_store(keeper);
    match manager.initialize_from_store().await {
        Ok(true) => Ok(manager),
        Ok(false) => Err(Error::SignIn),
        Err(e) => Err(Error::Connect(e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_way_back_nobody_started_is_lost() {
        let s = SignIns::default();
        for url in ["http://localhost/oauth/callback?state=x&code=y", "nonsense"] {
            assert_eq!(s.finish(url).await, Err(Error::SignInLost));
        }
        assert_eq!(s.server("x"), None);
        s.landed("x", 3);
        assert_eq!(s.server("x"), None);
    }

    #[test]
    fn the_state_is_read_from_the_address() {
        let url = "https://a.example/authorize?client_id=1&state=a%2Bb";
        assert_eq!(query(url, "state").as_deref(), Some("a+b"));
        assert_eq!(query(url, "code"), None);
    }
}
