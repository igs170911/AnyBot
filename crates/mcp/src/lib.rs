//! MCP client: the tools of the external MCP servers a person connected, offered to Bots like any other tool.
//!
//! * [`Mcp`] keeps one connection per server (a child process over stdio, or streamable HTTP), made when a Bot
//!   first needs it and made again after it failed. It is the toolbox's [`ToolSource`](anybot_tools::ToolSource):
//!   a Bot is offered `mcp__<server>__<tool>` for each tool of each enabled server it is linked to.
//! * Values of a setup that are secrets are opened when the connection is made, through [`Secrets`], which the
//!   server implements with its vault.
//! * Every tool of a server runs behind the gate's permit check. The gate lets a tool that says it only reads
//!   (`readOnlyHint`) run and asks about the others.
//! * A server that wants a sign-in gets one with OAuth ([`SignIns`]): the tokens are kept through [`Secrets`],
//!   sent only to the address they were given for, and renewed by themselves.
//! * MCP Apps (`io.modelcontextprotocol/ui`): a tool may name a `ui://` page that shows its result. A call of
//!   such a tool leaves an `mcp_app` detail for the chat; the page then reads itself and calls the tools a
//!   screen may call through [`Mcp::page`] and [`Mcp::app_call`]. Tools only a screen may call are never
//!   offered to a Bot.

mod app;
mod error;
mod manager;
mod name;
mod output;
mod secrets;
mod sign_in;
mod slot;
mod tool;
mod words;

pub use app::{EXTENSION, MIME};
pub use error::{Error, Result};
pub use manager::{Mcp, Offered, Page};
pub use name::tool_name;
pub use secrets::Secrets;
pub use sign_in::{SignIns, Target};
pub use slot::Status;
pub use words::own_description;
