//! How the agent reaches a model service; the server supplies the real one.

use std::future::Future;
use std::pin::Pin;

use anybot_provider::{Event, ProviderError, Request};
use tokio::sync::mpsc;

/// Starts a model call on a saved service.
pub trait Gateway: Send + Sync {
    /// Ask the service `provider_id`; the answer arrives as events. Failing
    /// before any event (no such service, key unreadable) is an `Err`.
    fn chat(
        &self,
        provider_id: i64,
        req: Request,
    ) -> Pin<Box<dyn Future<Output = Result<mpsc::Receiver<Event>, ProviderError>> + Send + '_>>;
}
