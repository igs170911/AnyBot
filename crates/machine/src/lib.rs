//! Machines: the host and the hands that run tools for it (`anybot join`).
//!
//! * [`Caps`] is what a hand reports about itself when it connects.
//! * The wire protocol, pairing, heartbeat and the remote executor build on
//!   it in the modules below.

mod caps;

pub use caps::{Caps, PROTOCOL, compatible};
