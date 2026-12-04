//! Why a hand could not pair or stay connected. The texts are for the command line, so they are English.

/// The port the host listens on unless the address says another.
pub const DEFAULT_PORT: u16 = 7700;

/// A hand that could not join or connect.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum JoinError {
    /// The host did not answer.
    #[error(
        "cannot reach {addr} ({why}); check that both computers are on the same network and that the firewall lets this port through"
    )]
    Unreachable {
        /// `ip:port` tried.
        addr: String,
        /// What the network said.
        why: String,
    },
    /// The code is wrong, used or too old.
    #[error("the pairing code is wrong or has run out; make a new one on the host")]
    CodeRefused,
    /// The host showed another identity than the one this hand paired with.
    #[error("the host's identity has changed; pair this computer again")]
    IdentityChanged,
    /// The host does not know this key (the machine was removed).
    #[error("the host does not know this computer any more; pair it again")]
    Removed,
    /// The two versions do not work together.
    #[error("this AnyBot ({mine}) does not work with the host's ({host}); update the older one")]
    Update {
        /// This hand's version.
        mine: String,
        /// The host's version.
        host: String,
    },
    /// Something else went wrong.
    #[error("{0}")]
    Other(String),
}

/// `host` or `host:port` as `(host, port)`.
pub fn split_addr(addr: &str) -> (String, u16) {
    let addr = addr.trim();
    // a bracketed IPv6 address with a port, or one without
    if let Some(rest) = addr.strip_prefix('[')
        && let Some((ip, tail)) = rest.split_once(']')
    {
        let port = tail.strip_prefix(':').and_then(|p| p.parse().ok());
        return (ip.to_owned(), port.unwrap_or(DEFAULT_PORT));
    }
    match addr.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') => match p.parse() {
            Ok(port) => (h.to_owned(), port),
            Err(_) => (addr.to_owned(), DEFAULT_PORT),
        },
        _ => (addr.to_owned(), DEFAULT_PORT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_with_and_without_a_port() {
        assert_eq!(split_addr("10.0.0.2"), ("10.0.0.2".into(), DEFAULT_PORT));
        assert_eq!(split_addr("10.0.0.2:7801"), ("10.0.0.2".into(), 7801));
        assert_eq!(split_addr("nas.local:9"), ("nas.local".into(), 9));
        assert_eq!(split_addr("[::1]:7"), ("::1".into(), 7));
        assert_eq!(split_addr("::1"), ("::1".into(), DEFAULT_PORT));
        assert!(JoinError::CodeRefused.to_string().contains("pairing code"));
    }
}
