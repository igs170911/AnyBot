//! Looking for Ollama: this machine first, then the host's own /24.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpStream;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout, timeout_at};

/// Ollama's default port.
pub const OLLAMA_PORT: u16 = 11434;
const CONNECT_LIMIT: Duration = Duration::from_millis(300);
const TOTAL_LIMIT: Duration = Duration::from_secs(3);
const MAX_CONCURRENT: usize = 64;

/// What to scan; tests change it so no real network is touched.
#[derive(Debug, Clone, Copy)]
pub struct ScanConfig {
    pub port: u16,
    /// Also scan the host's /24, not only this machine.
    pub lan: bool,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            port: OLLAMA_PORT,
            lan: true,
        }
    }
}

/// The host's IPv4 address on the network it reaches the internet through.
/// A UDP `connect` only picks a route; nothing is sent.
fn own_ipv4() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

async fn open(ip: Ipv4Addr, port: u16) -> bool {
    let addr = SocketAddr::from((ip, port));
    matches!(
        timeout(CONNECT_LIMIT, TcpStream::connect(addr)).await,
        Ok(Ok(_))
    )
}

/// Every host address of the /24 around `own`.
pub(super) fn neighbours(own: Ipv4Addr) -> Vec<Ipv4Addr> {
    let [a, b, c, _] = own.octets();
    (1..=254).map(|d| Ipv4Addr::new(a, b, c, d)).collect()
}

pub(super) async fn sweep(targets: Vec<Ipv4Addr>, port: u16) -> Vec<Ipv4Addr> {
    let gate = Arc::new(Semaphore::new(MAX_CONCURRENT));
    let mut tasks = JoinSet::new();
    for ip in targets {
        let gate = gate.clone();
        tasks.spawn(async move {
            let _permit = gate.acquire_owned().await.ok()?;
            open(ip, port).await.then_some(ip)
        });
    }
    let deadline = Instant::now() + TOTAL_LIMIT;
    let mut found = Vec::new();
    while let Ok(Some(done)) = timeout_at(deadline, tasks.join_next()).await {
        if let Ok(Some(ip)) = done {
            found.push(ip);
        }
    }
    found.sort();
    found
}

/// Hosts that answer on the port: 127.0.0.1 first, then the LAN, whole
/// scan within three seconds.
pub async fn scan(config: ScanConfig) -> Vec<Ipv4Addr> {
    let local = Ipv4Addr::LOCALHOST;
    let mut found = Vec::new();
    if open(local, config.port).await {
        found.push(local);
    }
    if !config.lan {
        return found;
    }
    let Some(own) = own_ipv4() else {
        return found;
    };
    let lan = sweep(neighbours(own), config.port).await;
    // A service listening on every interface also answers at our own address.
    let skip = (!found.is_empty()).then_some(own);
    found.extend(lan.into_iter().filter(|ip| Some(*ip) != skip));
    found
}

#[cfg(test)]
#[path = "scan_tests.rs"]
mod tests;
