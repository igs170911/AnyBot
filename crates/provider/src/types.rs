//! Requests and the unified stream events.

use serde::Serialize;
use serde_json::Value;

use crate::error::ErrorKind;

/// Who wrote a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Instructions to the model.
    System,
    /// The person.
    User,
    /// The model.
    Assistant,
}

/// One piece of a message.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Part {
    /// Plain text.
    Text(String),
    /// A picture the model may look at.
    Image {
        /// The file's name, for the notes that stand in for it.
        name: String,
        /// Media type, e.g. `image/png`.
        mime: String,
        /// The file's bytes.
        data: Vec<u8>,
    },
    /// A tool the model asked to run (in an assistant message).
    ToolUse {
        /// Call id; the result carries the same one.
        id: String,
        /// Function name.
        name: String,
        /// Arguments as JSON text.
        args_json: String,
    },
    /// What a tool call came to (in a user message).
    ToolResult {
        /// The call's id.
        id: String,
        /// What the tool returned, or why it did not run.
        content: String,
        /// Whether the call failed, was refused or was stopped.
        is_error: bool,
    },
    /// Claude's reasoning; only Claude models take it back, and only with
    /// the signature they gave it (in an assistant message).
    Thinking {
        /// The reasoning text.
        text: String,
        /// The signature that came with it.
        signature: String,
    },
}

/// One message of the conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Who wrote it.
    pub role: Role,
    /// What it says.
    pub content: Vec<Part>,
}

impl Message {
    /// Whether any part is a picture.
    pub fn has_image(&self) -> bool {
        self.content.iter().any(|p| matches!(p, Part::Image { .. }))
    }

    /// All parts as one text; a picture becomes a line saying it was left
    /// out (for services that take text only).
    pub fn text_joined(&self) -> String {
        self.content
            .iter()
            .map(|p| match p {
                Part::Text(t) => t.clone(),
                Part::Image { name, .. } => crate::words::image_left_out(name),
                Part::ToolUse {
                    name, args_json, ..
                } => crate::words::tool_call(name, args_json),
                Part::ToolResult { content, .. } => content.clone(),
                Part::Thinking { .. } => String::new(),
            })
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Whether any part is a tool call or a tool result.
    pub fn has_tools(&self) -> bool {
        self.content
            .iter()
            .any(|p| matches!(p, Part::ToolUse { .. } | Part::ToolResult { .. }))
    }

    /// A message of one text part.
    pub fn text(role: Role, text: impl Into<String>) -> Self {
        Self {
            role,
            content: vec![Part::Text(text.into())],
        }
    }
}

/// A function the model may call.
#[derive(Debug, Clone, PartialEq)]
pub struct Tool {
    /// Function name.
    pub name: String,
    /// What it does, for the model.
    pub description: String,
    /// JSON schema of the arguments.
    pub parameters: Value,
}

/// How hard the model should think.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Thinking {
    /// Leave it to the service.
    #[default]
    Auto,
    /// As little as possible.
    Fast,
    /// A middle amount.
    Balanced,
    /// As much as it takes.
    Deep,
}

/// How many output tokens one model call may produce when the caller sets no
/// limit (#686). An internal safety cap, not a user setting: the old AnyBot once
/// wrote 131,072 tokens in one call. 32,000 is far above any normal answer
/// and within what current models allow; an answer cut here is continued by
/// the turn (see the agent's `MAX_CONTINUE`).
pub const OUTPUT_CAP: u32 = 32_000;

/// The cap for `model`: Claude 3 models allow only 4,096 output tokens.
pub fn output_cap(model: &str) -> u32 {
    if model.contains("claude-3") {
        4096
    } else {
        OUTPUT_CAP
    }
}

/// A request to a model.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    /// Model id as the service names it.
    pub model: String,
    /// The conversation so far.
    pub messages: Vec<Message>,
    /// Functions the model may call.
    pub tools: Vec<Tool>,
    /// Thinking level.
    pub thinking: Thinking,
    /// Upper bound for the answer length.
    pub max_tokens: Option<u32>,
    /// Which conversation this belongs to. External agents keep one running
    /// program per conversation, and OpenAI-compatible services derive
    /// `prompt_cache_key` from it so repeated prefixes route to the same cache.
    pub session: Option<String>,
    /// Where an external agent hands back what it asks of AnyBot (tool
    /// calls, permission questions); `None` for chat only.
    pub host: Option<crate::HostLink>,
    /// Where an external agent works: the Bot's work folder. `None` (probes,
    /// one-off and background requests) keeps it in its own folder under
    /// AnyBot's data.
    pub cwd: Option<std::path::PathBuf>,
    /// The person's message when it starts with `/` and AnyBot has no such command: an external agent
    /// that offers it is given just this, so that it runs it.
    pub command: Option<String>,
}

impl Request {
    /// A request with one user message and defaults for the rest.
    pub fn ask(model: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            messages: vec![Message::text(Role::User, text)],
            tools: Vec::new(),
            thinking: Thinking::Auto,
            max_tokens: None,
            session: None,
            host: None,
            cwd: None,
            command: None,
        }
    }
}

/// Token counts of one call, normalized at the provider boundary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Usage {
    /// Uncached input tokens read (excludes `cache_read` and `cache_write`).
    pub input: u64,
    /// Tokens written.
    pub output: u64,
    /// Input tokens served from cache.
    pub cache_read: u64,
    /// Input tokens stored into cache.
    pub cache_write: u64,
}

impl Usage {
    /// Total input tokens processed (uncached + cache read + cache write).
    #[must_use]
    pub const fn input_total(&self) -> u64 {
        self.input + self.cache_read + self.cache_write
    }
}

/// Why the model stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DoneReason {
    /// Finished its answer.
    Stop,
    /// Hit the length limit.
    Length,
    /// Wants tools run.
    ToolCalls,
    /// Anything else, or not said.
    Other,
}

/// One thing that happens while a model answers.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// A piece of the answer.
    TextDelta {
        /// The new text.
        text: String,
    },
    /// A piece of the model's reasoning.
    ThinkingDelta {
        /// The new text.
        text: String,
    },
    /// A piece of a tool call's arguments, sent while the model is still
    /// writing them. All pieces of one call, in order, join to exactly the
    /// `args_json` of the `ToolCall` that follows. Protocols that give the
    /// arguments whole never send this.
    ToolArgsDelta {
        /// Call id (as known when this piece arrived).
        id: String,
        /// Function name (as known when this piece arrived).
        name: String,
        /// The new piece of the arguments text.
        delta: String,
    },
    /// A complete tool call.
    ToolCall {
        /// Call id.
        id: String,
        /// Function name.
        name: String,
        /// Arguments as JSON text.
        args_json: String,
    },
    /// The signature of the reasoning just streamed (Claude); it must go
    /// back with the reasoning text.
    ThinkingSignature {
        /// The signature.
        signature: String,
    },
    /// Token counts.
    Usage {
        /// Tokens read.
        input: u64,
        /// Tokens written.
        output: u64,
        /// Input tokens served from cache.
        cache_read: u64,
        /// Input tokens stored into cache.
        cache_write: u64,
    },
    /// How long an external agent says its own conversation is.
    ContextUsage {
        /// Tokens in it now.
        used: u64,
        /// What its model reads at most.
        size: u64,
    },
    /// How much of a subscription plan's allowance is used (Claude Code).
    /// One kind per event.
    PlanUsage {
        /// The limit's kind, e.g. `five_hour` or `seven_day`.
        kind: String,
        /// Percent used, 0 to 100; `None` when not said.
        percent: Option<f64>,
        /// When the allowance resets, milliseconds since the Unix epoch.
        resets_at_ms: Option<i64>,
        /// `allowed`, `allowed_warning` or `rejected`.
        status: String,
    },
    /// A line for the chat itself, not part of the answer (an external agent
    /// was stopped for acting without asking).
    Notice {
        /// What to tell the user.
        text: String,
    },
    /// A small remark about this answer, shown with it (for example that the
    /// chosen model could not be used).
    Note {
        /// What to tell the user.
        text: String,
    },
    /// The answer is complete.
    Done {
        /// Why it stopped.
        reason: DoneReason,
    },
    /// The call failed.
    Error {
        /// What went wrong.
        kind: ErrorKind,
        /// Short message for the user.
        message: String,
    },
}

impl Event {
    /// An error event.
    pub fn error(e: crate::ProviderError) -> Self {
        Self::Error {
            kind: e.kind,
            message: e.message,
        }
    }

    /// Whether this event shows the model has started answering (any text, thinking, or part of
    /// a call). After one, the same request is never asked again from the start.
    pub fn is_output(&self) -> bool {
        matches!(
            self,
            Self::TextDelta { .. }
                | Self::ThinkingDelta { .. }
                | Self::ToolArgsDelta { .. }
                | Self::ToolCall { .. }
        )
    }
}

#[cfg(test)]
#[path = "types_tests.rs"]
mod tests;
