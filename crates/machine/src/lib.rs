//! Machines: the host and the hands that run tools for it (`anybot join`).
//!
//! * [`Caps`] is what a hand reports about itself when it connects.
//! * [`Msg`] is the one message type both sides speak; a [`Link`] carries it.
//! * [`Hub`] is the host's side (pairing, handshake, heartbeat); [`pair`]
//!   is the hand's side of pairing, and the hand trusts only the authority it
//!   met then ([`pin`]).

mod ask;
mod calls;
mod caps;
mod error;
mod hand;
mod hand_file;
mod hub;
mod inputs;
mod job_cursor;
mod join;
mod link;
mod live;
pub mod pin;
mod progress;
mod proto;
mod remote;
mod rules;
mod state;
mod token;
mod update;
mod use_machine;
mod words;

pub use ask::{Asker, RemoteFills, RemoteGate, RemotePostCheck};
pub use caps::{Caps, PROTOCOL, ScreenState, compatible};
pub use error::{DEFAULT_PORT, JoinError, split_addr};
pub use hand::{Ended, Hand, Rechecker};
pub use hub::{Hub, Identity, LiveWatch, Timing, now_ms};
pub use inputs::merge;
pub use join::{ANSWER_WAIT, next_msg, open, pair};
pub use link::{Link, link_of};
pub use live::{LiveBrowser, LiveScreen};
pub use proto::{
    BLOB_BYTES, CHUNK_CHARS, LIVE_BROWSER, LIVE_STREAM, Msg, PROGRESS, UPDATE_BYTES, VIDEO,
    VIDEO_ERROR, parse_update_piece, parse_video, parse_video_error, split, update_frame,
    video_error_frame, video_frame,
};
pub use remote::REMOTE_TOOLS;
pub use rules::HandRules;
pub use state::Saved;
pub use token::{SessionCheck, TTL_MS, sign};
pub use update::{SelfUpdate, UpdateFile, UpdateSource};
pub use use_machine::UseMachine;
