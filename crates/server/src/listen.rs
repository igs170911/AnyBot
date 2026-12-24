//! Opening the listening socket, trying the next ports when one is busy.

use std::io;
use std::net::SocketAddr;

use tokio::net::TcpListener;

/// How many ports after the wanted one are tried.
pub const FALLBACK_PORTS: u16 = 20;

/// Bind `ip:port`; if the port is busy try the following ones, up to
/// [`FALLBACK_PORTS`] more. Returns the listener and the port it got.
pub async fn bind(ip: &str, port: u16) -> io::Result<(TcpListener, u16)> {
    let ip: std::net::IpAddr = ip.parse().map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("bad address {ip}: {e}"),
        )
    })?;
    let mut last = io::Error::new(io::ErrorKind::AddrInUse, "no port available");
    for p in port..=port.saturating_add(FALLBACK_PORTS) {
        match TcpListener::bind(SocketAddr::new(ip, p)).await {
            Ok(listener) => {
                let got = listener.local_addr()?.port();
                return Ok((listener, got));
            }
            Err(e) if e.kind() == io::ErrorKind::AddrInUse => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn busy_port_moves_to_next() {
        let (first, port) = bind("127.0.0.1", 0).await.unwrap();
        let (second, moved) = bind("127.0.0.1", port).await.unwrap();
        assert_ne!(moved, port);
        assert!(moved > port && moved <= port + FALLBACK_PORTS);
        drop((first, second));
    }

    #[tokio::test]
    async fn an_address_that_is_none_or_not_this_computers_is_refused_with_the_reason() {
        let bad = bind("not an address", 0).await.unwrap_err();
        assert!(bad.to_string().contains("bad address not an address"));
        // TEST-NET-1 is nobody's: no other port would help
        let other = bind("192.0.2.1", 0).await.unwrap_err();
        assert_ne!(other.kind(), io::ErrorKind::AddrInUse);
    }

    #[tokio::test]
    async fn every_port_taken_is_said() {
        let (port, _all) = (30_000u16..60_000)
            .step_by(50)
            .find_map(|p| {
                let all: io::Result<Vec<_>> = (p..=p + FALLBACK_PORTS)
                    .map(|p| std::net::TcpListener::bind(("127.0.0.1", p)))
                    .collect();
                all.ok().map(|l| (p, l))
            })
            .unwrap();
        let e = bind("127.0.0.1", port).await.unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AddrInUse);
    }
}
