//! The interfaces between the conversation loop and what it runs: [`Tool`],
//! [`Gate`], [`Toolbox`], the [`Permit`] a tool is run with, and the seams of
//! the sandbox ([`Sandbox`], [`Hide`], [`Closed`]).
//!
//! * The permission gate (`anybot-gate`) implements [`Gate`]: `check` waits
//!   for the user's decision when it must ask (the chat shows 「等你允許」 for
//!   as long as `check` has not returned) and answers [`Verdict`]; `hides`
//!   removes the tools whose rule says 「一律擋」 from the list the model sees
//!   (FR-loop-2). Install it with [`Toolbox::with_gate`].
//! * The file and command tools (`anybot-files`) implement [`Tool`] and are
//!   added with [`Toolbox::with_tools`]. A tool that belongs to one of the Bot's
//!   「能做什麼」 switches names it in [`Tool::category`] (`files`, `browser`,
//!   `screen`). A tool that starts a process must stop it when its future is
//!   dropped (`kill_on_drop`) or when `ctx.cancelled()` resolves: both happen
//!   when the user presses stop (FR-loop-16).
//! * Every Bot also has the built-in tools: `now`, `wait`, `work_notes` and
//!   `ask_user`, whose answers come in through [`Toolbox::questions`].

mod address;
mod args;
mod ask;
mod browser_page;
mod builtin;
mod copies;
mod curate;
mod describe;
mod embed;
mod fills;
mod follow;
mod gate;
pub mod group;
mod items;
mod machines;
pub mod needs;
mod notes;
pub mod paths;
mod permit;
mod picture;
mod post_check;
mod prompt_context;
mod react;
mod sandbox;
mod source;
mod spot;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
mod tool;
mod toolbox;
pub mod watchdog;
mod words;
mod wraps;
mod zone;

#[cfg(test)]
mod tests;

pub use address::internal_ip;
pub use anybot_core::tool_error::ToolErrorKind;
pub use args::coerce as coerce_args;
pub use ask::{ASK_WAIT, Questions};
pub use browser_page::{BrowserPage, NoBrowserPage};
pub use builtin::builtin_tools;
pub use copies::{Copies, LentCopy, NoCopies};
pub use curate::{Curator, Curators, ModelAsk, NoCurator};
pub use describe::{Note, render};
pub use embed::{EmbedState, Embedder, NoEmbedder};
pub use fills::{FillInfo, Fills, NoFills, VaultFills};
pub use gate::{Gate, GateCall, NoGate, Verdict};
pub use items::{Follow, ItemScan, ItemSender, Items, channel as items_channel};
pub use machines::{Machines, NoMachines, USE_MACHINE};
pub use notes::{NOTES_EVENT, notes_text};
pub use permit::{Permit, PermitCheck, RefuseAll, guarded};
pub use picture::save_picture;
pub use post_check::{NoPostCheck, PostCheck};
pub use prompt_context::{
    Carried, MANUAL_MARK, NoContext, Piece, PromptContext, join as join_pieces, split_manual,
};
pub use sandbox::{Closed, Hide, NoSandbox, Sandbox, SandboxCall};
pub use source::{MCP_PREFIX, MCP_READ_ONLY, ToolSource, gate_category};
pub use spot::{Field, Spot};
pub use tool::{BoxFuture, MAX_RESULT_CHARS, Tool, ToolContext, ToolOutput, clip, clipped};
pub use toolbox::Toolbox;
pub use wraps::Wraps;
pub use zone::{TIMEZONE, host_zone, zone};
