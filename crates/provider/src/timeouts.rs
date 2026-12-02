//! Time limits, read from the settings list.

use std::time::Duration;

use serde_json::Value;

/// Setting key of the connect timeout.
pub const CONNECT_KEY: &str = "provider.connect_timeout_s";
/// Setting key of the first-token timeout.
pub const FIRST_TOKEN_KEY: &str = "provider.first_token_timeout_s";
/// Setting key of the idle timeout.
pub const IDLE_KEY: &str = "provider.idle_timeout_s";

/// How long to wait at each stage of a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    /// Opening the connection.
    pub connect: Duration,
    /// From sending the request to the first piece of answer.
    pub first_token: Duration,
    /// Silence allowed between pieces once the answer has started.
    pub idle: Duration,
}

impl Timeouts {
    /// Read the three values through `lookup`, which returns the stored
    /// value of a key or `None`; missing or unusable values fall back to the
    /// default in the settings list.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<Value>) -> Self {
        let secs = |key: &str| {
            let def = anybot_core::find(key).map(|d| d.default_value());
            let n = lookup(key)
                .filter(|v| anybot_core::validate(key, v).is_ok())
                .or(def)
                .and_then(|v| v.as_u64())
                .unwrap_or(1);
            Duration::from_secs(n)
        };
        Self {
            connect: secs(CONNECT_KEY),
            first_token: secs(FIRST_TOKEN_KEY),
            idle: secs(IDLE_KEY),
        }
    }
}

impl Default for Timeouts {
    fn default() -> Self {
        Self::from_lookup(|_| None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // NFR-prov-5
    #[test]
    fn timeouts_come_from_settings() {
        let d = Timeouts::default();
        assert_eq!(d.connect, Duration::from_secs(15));
        assert_eq!(d.first_token, Duration::from_secs(120));
        assert_eq!(d.idle, Duration::from_secs(35));
        let t = Timeouts::from_lookup(|k| (k == IDLE_KEY).then(|| json!(50)));
        assert_eq!(t.idle, Duration::from_secs(50));
        assert_eq!(t.connect, Duration::from_secs(15));
        // an out-of-range stored value is ignored
        let t = Timeouts::from_lookup(|_| Some(json!(0)));
        assert_eq!(t, d);
    }
}
