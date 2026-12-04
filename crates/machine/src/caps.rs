//! What a hand reports when it connects (FR-mach-6), and whether its version works with the host's (FR-mach-10).

use serde::{Deserialize, Serialize};

/// The version of the wire protocol; a hand and a host that differ do not talk (FR-mach-10).
pub const PROTOCOL: u32 = 1;

/// What a machine can do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caps {
    /// `linux`, `macos` or `windows`.
    pub os: String,
    /// `x86_64`, `aarch64`…
    pub arch: String,
    /// Whether it has a desktop to look at (screen tools).
    pub screen: bool,
    /// Whether a Chromium-family browser is installed.
    pub browser: bool,
    /// Whether commands can be closed in a sandbox there.
    pub sandbox: bool,
    /// The AnyBot version it runs.
    pub version: String,
    /// The wire protocol it speaks.
    pub protocol: u32,
}

impl Caps {
    /// What this machine reports, with `browser` and `sandbox` as the caller found them.
    pub fn here(screen: bool, browser: bool, sandbox: bool) -> Self {
        Self {
            os: std::env::consts::OS.to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
            screen,
            browser,
            sandbox,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            protocol: PROTOCOL,
        }
    }

    /// As the JSON the machine table keeps.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_owned())
    }

    /// Read what the table kept; an empty or old text gives `None`.
    pub fn from_json(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }
}

/// Whether a hand that speaks `hand` can work with this host.
pub fn compatible(hand: u32) -> bool {
    hand == PROTOCOL
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-mach-6
    #[test]
    fn caps_round_trip_through_json() {
        let c = Caps::here(false, true, true);
        assert_eq!(Caps::from_json(&c.to_json()), Some(c.clone()));
        assert_eq!(c.protocol, PROTOCOL);
        assert!(!c.os.is_empty() && !c.version.is_empty());
        assert_eq!(Caps::from_json("{}"), None);
    }

    // FR-mach-10
    #[test]
    fn only_the_same_protocol_is_compatible() {
        assert!(compatible(PROTOCOL));
        assert!(!compatible(PROTOCOL + 1));
        assert!(!compatible(0));
    }
}
