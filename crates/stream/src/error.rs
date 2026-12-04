//! What can go wrong getting, loading or running the encoder and the WebRTC sessions.

/// An error of this crate.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The encoder library is not there and could not be fetched (`why` is for people to read).
    #[error("the video encoder is not ready: {why}")]
    NotReady { why: String },
    /// The encoder refused a picture.
    #[error("encoding failed: {0}")]
    Encode(String),
    /// The browser's offer was not usable.
    #[error("bad offer: {0}")]
    Offer(String),
    /// No UDP port was free.
    #[error("no free UDP port for the video")]
    NoPort,
}
