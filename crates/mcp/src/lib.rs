//! MCP client: the tools of the external MCP servers a person connected, offered to Bots like any other tool.
//!
//! * [`Mcp`] keeps one connection per server (a child process over stdio, or streamable HTTP), made when a Bot
//!   first needs it and made again after it failed. It is the toolbox's [`ToolSource`](anybot_tools::ToolSource):
//!   a Bot is offered `mcp__<server>__<tool>` for each tool of each enabled server it is linked to.
//! * Values of a setup that are secrets are opened when the connection is made, through [`Secrets`], which the
//!   server implements with its vault.
//! * Every tool of a server runs behind the gate's permit check. The gate lets a tool that says it only reads
//!   (`readOnlyHint`) run and asks about the others.

mod error;
mod manager;
mod name;
mod output;
mod secrets;
mod slot;
mod tool;
mod words;

pub use error::{Error, Result};
pub use manager::{Mcp, Offered};
pub use name::tool_name;
pub use secrets::Secrets;
pub use slot::Status;
pub use words::own_description;
