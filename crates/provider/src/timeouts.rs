//! Time limits of a call: fixed internal values (wiki 103 cut the three
//! settings; nobody had a reason to change them).

use std::time::Duration;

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

impl Default for Timeouts {
    /// 15 s to connect, 120 s to the first piece, 35 s of silence.
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(15),
            first_token: Duration::from_secs(120),
            idle: Duration::from_secs(35),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // NFR-prov-5
    #[test]
    fn the_time_limits_are_the_old_defaults() {
        let d = Timeouts::default();
        assert_eq!(d.connect, Duration::from_secs(15));
        assert_eq!(d.first_token, Duration::from_secs(120));
        assert_eq!(d.idle, Duration::from_secs(35));
    }
}
