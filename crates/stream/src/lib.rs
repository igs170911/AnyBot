//! The live video of a screen (FR-scr-14): shrink and encode what a screen shows as H.264 with Cisco's
//! encoder, share one encoder between everyone watching, and serve the video to each browser over WebRTC.
//! It knows nothing of screens, machines or HTTP: the server and the hand give it pictures and a socket.

mod encoder;
mod error;
mod feed;
mod pace;
mod provision;
mod rate;
mod session;
mod streams;
mod yuv;

#[cfg(any(test, feature = "test-support"))]
pub use encoder::Fixed;
pub use encoder::{CiscoMaker, Encoder, H264, Make};
pub use error::Error;
pub use feed::{Au, Grab, Look, Out, run};
pub use pace::{Pace, Turn};
pub use provision::{Entry, Provision, VERSION, check_and_unpack, pinned};
pub use rate::{Line, RATES, Rate};
pub use session::{PORTS, answer};
pub use streams::{Producer, Streams, Viewer};
pub use yuv::{I420, Raster, convert, fit};
