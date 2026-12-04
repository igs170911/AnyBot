//! Machines: the host and the hands that run tools for it (`anybot join`).
//!
//! * [`Caps`] is what a hand reports about itself when it connects.
//! * [`Msg`] is the one message type both sides speak; a [`Link`] carries it.
//! * [`Hub`] is the host's side (pairing, handshake, heartbeat); [`pair`]
//!   is the hand's side of pairing, and the hand trusts only the authority it
//!   met then ([`pin`]).

mod calls;
mod caps;
mod error;
mod hand;
mod hub;
mod join;
mod link;
pub mod pin;
mod proto;
mod state;
mod token;
mod words;

pub use caps::{Caps, PROTOCOL, compatible};
pub use error::{DEFAULT_PORT, JoinError, split_addr};
pub use hand::{Ended, Hand};
pub use hub::{Hub, Identity, Timing};
pub use join::{ANSWER_WAIT, next_msg, open, pair};
pub use link::{Link, link_of};
pub use proto::{BLOB_BYTES, CHUNK_CHARS, Msg, split};
pub use state::Saved;
pub use token::{SessionCheck, TTL_MS, sign};
