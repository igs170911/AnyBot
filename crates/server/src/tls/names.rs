//! The names this machine answers to: what the site certificate must cover.

use std::net::IpAddr;

/// The host name of this machine, lower case; `anybot` if it has none.
pub(crate) fn hostname() -> String {
    let name = gethostname::gethostname().to_string_lossy().to_lowercase();
    let name = name.trim_end_matches(".local").to_owned();
    if name.is_empty() {
        "anybot".to_owned()
    } else {
        name
    }
}

/// Addresses of the network interfaces that are not loopback or link-local.
pub(crate) fn lan_ips() -> Vec<IpAddr> {
    let found = if_addrs::get_if_addrs().unwrap_or_default();
    let mut ips: Vec<IpAddr> = found
        .into_iter()
        .map(|i| i.ip())
        .filter(|ip| !ip.is_loopback() && !ip.is_unspecified() && !is_link_local(*ip))
        .collect();
    ips.sort();
    ips.dedup();
    ips
}

fn is_link_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.is_link_local(),
        IpAddr::V6(v) => v.segments()[0] & 0xffc0 == 0xfe80,
    }
}

/// Every name a site certificate must list: the host name first, then
/// `<host>.local`, `localhost`, the loopback addresses and `ips`.
pub(crate) fn site_names(host: &str, ips: &[IpAddr]) -> Vec<String> {
    let mut names = vec![
        host.to_owned(),
        format!("{host}.local"),
        "localhost".to_owned(),
        "127.0.0.1".to_owned(),
        "::1".to_owned(),
    ];
    names.extend(ips.iter().map(ToString::to_string));
    names.dedup();
    names
}

/// The names of this machine right now.
pub(crate) fn detect() -> Vec<String> {
    site_names(&hostname(), &lan_ips())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_start_with_host_and_cover_loopback() {
        let ip: IpAddr = "10.0.0.25".parse().unwrap();
        let n = site_names("mac", &[ip]);
        assert_eq!(n[0], "mac");
        for want in ["mac.local", "localhost", "127.0.0.1", "::1", "10.0.0.25"] {
            assert!(n.iter().any(|x| x == want), "{want}");
        }
    }
}
