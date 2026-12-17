//! The seam between an external agent and AnyBot's own loop: what the agent
//! asks of AnyBot during a turn (run a tool, answer a permission question,
//! note an action it took itself) goes to the loop as a [`HostCall`], and the
//! loop answers through the call's `reply`.

use serde_json::Value;
use tokio::sync::{mpsc, oneshot};

/// A picture a tool result carries back to the agent (such as a screenshot).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolImage {
    /// Image MIME type (e.g. `image/png`, `image/jpeg`).
    pub mime: String,
    /// Raw encoded image bytes.
    pub data: Vec<u8>,
}

/// What a tool call of the agent came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolReply {
    /// The tool's output, or why it did not run.
    pub text: String,
    /// Whether the call failed, was refused or was stopped.
    pub is_error: bool,
    /// Optional picture attached to the tool result.
    pub image: Option<ToolImage>,
}

/// The agent asks whether it may do something (`session/request_permission`),
/// already read into the tool names and arguments AnyBot's rules know.
#[derive(Debug, Clone, PartialEq)]
pub struct PermissionAsk {
    /// The agent's id for the tool call.
    pub id: String,
    /// What the agent calls it, for the steps list.
    pub title: String,
    /// The AnyBot tool this counts as (`shell`, `read_file`, `edit_file`,
    /// or `acp_<kind>`), so the rules apply.
    pub tool: String,
    /// The arguments the rules look at (`command`, `path`).
    pub args: Value,
    /// It touches nothing of the person's: it only reads or changes files in
    /// the agent's own working folder of this conversation (the empty folder
    /// AnyBot made for it), or it is a bookkeeping tool of the agent itself.
    pub own: bool,
}

/// A file the agent says it wrote or changed (an `edit` call that completed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEdit {
    /// The path as the agent gave it (absolute when it follows the protocol).
    pub path: String,
    /// The agent gave no earlier text: the file was made.
    pub created: bool,
    /// The text before and after, when the agent sent both and they are small.
    pub change: Option<(String, String)>,
}

/// One thing the agent asks of the loop.
#[derive(Debug)]
pub enum HostCall {
    /// Run an AnyBot tool (from the agent's MCP connection).
    Tool {
        /// Tool name.
        name: String,
        /// Arguments.
        args: Value,
        /// Where the answer goes.
        reply: oneshot::Sender<ToolReply>,
    },
    /// May the agent do this? `true` to allow it, `false` to refuse.
    Permission {
        /// The question.
        ask: PermissionAsk,
        /// Where the answer goes.
        reply: oneshot::Sender<bool>,
    },
    /// The agent did something without asking; it counts as a step.
    Acted {
        /// The question, as for a permission.
        ask: PermissionAsk,
        /// Where the answer goes.
        reply: oneshot::Sender<Acting>,
    },
    /// The agent reports how a call it made came out: `ok` when it completed.
    Settled {
        /// The agent's id for the tool call.
        id: String,
        /// Whether it completed.
        ok: bool,
        /// The file an `edit` call that completed changed.
        edit: Option<FileEdit>,
    },
}

/// What the loop makes of something the agent did without asking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Acting {
    /// Counted as a step; the agent goes on.
    Go,
    /// The turn is over (the user stopped it, or declined more steps).
    Stop,
    /// The rules would not have let it happen without a question: the agent
    /// is stopped and the user is told it acted before asking.
    Guard,
}

/// The sending end the loop gives with a request. Cheap to clone.
#[derive(Debug, Clone)]
pub struct HostLink {
    tx: mpsc::Sender<HostCall>,
}

impl PartialEq for HostLink {
    fn eq(&self, other: &Self) -> bool {
        self.tx.same_channel(&other.tx)
    }
}

impl HostLink {
    /// A link and the receiver the loop reads calls from.
    pub fn new() -> (Self, mpsc::Receiver<HostCall>) {
        let (tx, rx) = mpsc::channel(8);
        (Self { tx }, rx)
    }

    /// Ask the loop to run a tool; `None` if the loop is gone (the turn ended
    /// or was stopped).
    pub async fn tool(&self, name: String, args: Value) -> Option<ToolReply> {
        let (reply, got) = oneshot::channel();
        self.tx
            .send(HostCall::Tool { name, args, reply })
            .await
            .ok()?;
        got.await.ok()
    }

    /// Ask the loop about a permission question. A gone loop is a refusal.
    pub async fn permission(&self, ask: PermissionAsk) -> bool {
        let (reply, got) = oneshot::channel();
        let sent = self.tx.send(HostCall::Permission { ask, reply }).await;
        sent.is_ok() && got.await.unwrap_or(false)
    }

    /// Tell the loop how a call the agent made came out (S-5). Nothing is
    /// answered; a gone loop has nothing to settle.
    pub async fn settled(&self, id: String, ok: bool, edit: Option<FileEdit>) {
        let _ = self.tx.send(HostCall::Settled { id, ok, edit }).await;
    }

    /// Tell the loop about an action the agent took itself.
    pub async fn acted(&self, ask: PermissionAsk) -> Acting {
        let (reply, got) = oneshot::channel();
        let sent = self.tx.send(HostCall::Acted { ask, reply }).await;
        match sent {
            Ok(()) => got.await.unwrap_or(Acting::Stop),
            Err(_) => Acting::Stop,
        }
    }
}
