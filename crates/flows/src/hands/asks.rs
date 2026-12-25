//! What goes over between the engine and the hands: a Bot's task and answer, an output, why a card failed.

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
    /// The workflow failed: not a card's task but its repair.
    pub repair: bool,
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
