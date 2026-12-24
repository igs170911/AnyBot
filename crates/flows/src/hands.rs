//! What the engine needs from AnyBot (a Bot's turn, a model's answer, an output); the server implements it with the agent.

use std::{future::Future, pin::Pin};
/// A boxed future (the trait stays object safe).
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Why a card failed: `@i18n:` text or the words of whoever failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fail(pub String);

/// A Bot is asked to do a card's task (FR-wf-5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotAsk {
    /// The Bot.
    pub bot: i64,
    /// The workflow's name, for the conversation's title.
    pub flow: String,
    /// The card's step number, for the conversation's title.
    pub step: usize,
    /// The message.
    pub text: String,
    /// Ids of files that go along as attachments.
    pub files: Vec<String>,
    /// The same key twice sends one message (a repeated start).
    pub key: String,
    /// A schedule's: titled 「〔排程〕名稱 日期」 (FR-sch-5).
    pub scheduled: bool,
}

/// How a Bot's turn ended.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Answer {
    /// Its last answer.
    pub text: String,
    /// Ids of the files it sent in that turn.
    pub files: Vec<String>,
}

/// Where an output card puts the result (FR-wf-9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputAsk {
    /// The workflow's name.
    pub flow: String,
    /// The workflow's number (where a notification opens).
    pub flow_id: i64,
    /// Into this Bot's chat.
    pub bot: Option<i64>,
    /// Tell the person.
    pub notify: bool,
    /// Keep it as a file of this Bot.
    pub save_as: Option<i64>,
    /// For the notification: the text with 「{結果}」 as the first line.
    pub text: String,
    /// For the chat and the file: the text with 「{結果}」 as the whole result.
    pub result: String,
    /// Files handed on.
    pub files: Vec<String>,
}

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
