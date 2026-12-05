//! The address other computers reach this AnyBot at: the one the page was opened with, or a LAN address when it was `localhost`.

use axum::http::{HeaderMap, header};

use crate::state::AppState;

/// `(host, port)` another computer on the network can dial (a hand pairing, a webhook's caller).
pub(crate) fn reach(state: &AppState, headers: &HeaderMap) -> (String, u16) {
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    let (name, port) = anybot_machine::split_addr(host);
    let loopback = name == "localhost"
        || name
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
    let name = if loopback || name.is_empty() {
        state
            .tls()
            .names()
            .into_iter()
            .find(|n| {
                n.parse::<std::net::Ipv4Addr>()
                    .is_ok_and(|ip| !ip.is_loopback())
            })
            .unwrap_or(name)
    } else {
        name
    };
    (name, port)
}

/// `host:port`, with brackets around an IPv6 address.
pub(crate) fn host_port(name: &str, port: u16) -> String {
    if name.contains(':') {
        format!("[{name}]:{port}")
    } else {
        format!("{name}:{port}")
    }
}

#[cfg(test)]
mod tests {
    use super::host_port;

    #[test]
    fn an_ipv6_address_gets_brackets() {
        assert_eq!(host_port("10.0.0.5", 7700), "10.0.0.5:7700");
        assert_eq!(host_port("fe80::1", 7700), "[fe80::1]:7700");
    }
}
