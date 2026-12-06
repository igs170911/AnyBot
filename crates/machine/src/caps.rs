//! What a hand reports when it connects (FR-mach-6), and whether its version works with the host's (FR-mach-10).

use serde::{Deserialize, Serialize};

/// The version of the wire protocol; a hand and a host that differ do not talk (FR-mach-10).
pub const PROTOCOL: u32 = 4;

/// Whether the screen tool can be used on a machine, and why not (FR-scr-24).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenState {
    pub ready: bool,
    /// Why it is not ready, as a code the web translates (`no_driver`, `download_failed`…); empty when ready.
    #[serde(default)]
    pub code: String,
    /// What the code's sentence mentions.
    #[serde(default)]
    pub params: serde_json::Value,
}

/// What a machine can do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caps {
    /// `linux`, `macos` or `windows`.
    pub os: String,
    /// `x86_64`, `aarch64`…
    pub arch: String,
    /// Whether it has a desktop to look at (screen tools).
    pub screen: bool,
    /// Whether the screen tool works there; `None` when it was not checked (nothing was downloaded yet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_state: Option<ScreenState>,
    /// Whether a Chromium-family browser is installed.
    pub browser: bool,
    /// Whether commands can be closed in a sandbox there.
    pub sandbox: bool,
    /// The AnyBot version it runs.
    pub version: String,
    /// What it has of the list of what AnyBot needs (FR-set-34); `None` from a hand of an older version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<anybot_tools::needs::Report>,
    /// The wire protocol it speaks.
    pub protocol: u32,
    /// Whether it can update itself when the host sends [`crate::Msg::Update`]
    /// (hands from before #138 cannot: they are updated by running the installer there).
    #[serde(default)]
    pub updates: bool,
}

impl Caps {
    /// What this machine reports, with `browser` and `sandbox` as the caller found them.
    pub fn here(screen: bool, browser: bool, sandbox: bool) -> Self {
        Self {
            os: std::env::consts::OS.to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
            screen,
            screen_state: None,
            browser,
            sandbox,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            needs: None,
            protocol: PROTOCOL,
            updates: false,
        }
    }

    /// The same, with what was found of the list of what AnyBot needs.
    #[must_use]
    pub fn with_needs(mut self, needs: anybot_tools::needs::Report) -> Self {
        self.needs = Some(needs);
        self
    }

    /// The same, with what is known about the screen tool.
    #[must_use]
    pub fn with_screen_state(mut self, state: Option<ScreenState>) -> Self {
        self.screen_state = state;
        self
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

    // FR-set-34
    #[test]
    fn a_hand_reports_what_it_lacks_and_an_old_one_reports_nothing() {
        let c = Caps::here(false, true, true);
        assert!(!c.to_json().contains("needs"));
        let report = anybot_tools::needs::Report {
            items: vec![anybot_tools::needs::Found {
                id: "libreoffice".into(),
                state: anybot_tools::needs::State::Missing,
                version: String::new(),
                at: String::new(),
            }],
            manager: "apt-get".into(),
        };
        let c = c.with_needs(report.clone());
        assert_eq!(
            Caps::from_json(&c.to_json()).and_then(|c| c.needs),
            Some(report)
        );
    }

    // FR-scr-24
    #[test]
    fn the_state_of_the_screen_tool_travels_with_the_caps_and_is_optional() {
        let c = Caps::here(true, false, true);
        assert!(!c.to_json().contains("screen_state"));
        let s = ScreenState {
            ready: false,
            code: "download_failed".into(),
            params: serde_json::json!({"why": "x"}),
        };
        let c = c.with_screen_state(Some(s.clone()));
        assert_eq!(
            Caps::from_json(&c.to_json()).and_then(|c| c.screen_state),
            Some(s)
        );
    }

    // FR-mach-10
    #[test]
    fn only_the_same_protocol_is_compatible() {
        assert!(compatible(PROTOCOL));
        assert!(!compatible(PROTOCOL + 1));
        assert!(!compatible(0));
    }
}
