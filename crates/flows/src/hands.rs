//! What the engine needs from AnyBot (a Bot's turn, a model's answer, an output); the server implements it with the agent.

use std::{future::Future, pin::Pin};

mod asks;

pub use asks::{Answer, BotAsk, Fail, OutputAsk};

/// A boxed future (the trait stays object safe).
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The engine's way to reach Bots and models.
pub trait Hands: Send + Sync {
    /// Send the message in a new conversation of the Bot; its id, not waiting for the answer.
    fn start_bot(&self, ask: BotAsk) -> BoxFuture<'_, Result<i64, Fail>>;
    /// Wait for the end of the turn (going on with one a restart cut off) and give its answer.
    fn bot_answer(&self, thread_id: i64) -> BoxFuture<'_, Result<Answer, Fail>>;
    /// Stop the conversation's turn.
    fn stop_bot(&self, thread_id: i64);
    /// One question to a model: no Bot, no tools (FR-wf-6).
    fn ask_model(
        &self,
        provider_id: i64,
        model: String,
        system: String,
        prompt: String,
    ) -> BoxFuture<'_, Result<String, Fail>>;
    /// The words a public web page shows now, one line per piece of text.
    fn read_page(&self, url: String) -> BoxFuture<'_, Result<String, Fail>>;
    /// Put a result where an output card says.
    fn output(&self, out: OutputAsk) -> BoxFuture<'_, Result<(), Fail>>;
}
