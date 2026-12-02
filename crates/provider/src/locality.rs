//! Where a service lives, worked out from its address.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use reqwest::Url;
use serde::Serialize;

/// How far away a service is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Locality {
    /// On this computer.
    Local,
    /// On the home or office network.
    Lan,
    /// On the internet.
    Cloud,
}

/// Check that `base_url` is an http(s) address with a host, and return it
/// without a trailing slash.
pub fn normalize_base_url(base_url: &str) -> Option<String> {
    let url = Url::parse(base_url.trim()).ok()?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return None;
    }
    Some(url.as_str().trim_end_matches('/').to_owned())
}

fn lan_v4(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_link_local()
}

fn lan_v6(ip: Ipv6Addr) -> bool {
    let first = ip.segments()[0];
    (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
}

/// Locality of `base_url`: loopback is local; private, link-local and
/// `.local` names are on the LAN; anything else is cloud.
pub fn locality(base_url: &str) -> Locality {
    let Ok(url) = Url::parse(base_url) else {
        return Locality::Cloud;
    };
    let Some(host) = url.host_str() else {
        return Locality::Cloud;
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = host.parse::<IpAddr>() {
        return match ip {
            _ if ip.is_loopback() => Locality::Local,
            IpAddr::V4(v) if lan_v4(v) => Locality::Lan,
            IpAddr::V6(v) if lan_v6(v) => Locality::Lan,
            _ => Locality::Cloud,
        };
    }
    let host = host.to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".localhost") {
        Locality::Local
    } else if host.ends_with(".local") {
        Locality::Lan
    } else {
        Locality::Cloud
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-prov-6
    #[test]
    fn locality_from_url() {
        let l = |u| locality(u);
        assert_eq!(l("http://localhost:11434/v1"), Locality::Local);
        assert_eq!(l("http://127.0.0.1:8080"), Locality::Local);
        assert_eq!(l("http://[::1]:8080/v1"), Locality::Local);
        assert_eq!(l("http://192.168.1.20:11434/v1"), Locality::Lan);
        assert_eq!(l("http://10.0.0.5/v1"), Locality::Lan);
        assert_eq!(l("http://172.20.1.1/v1"), Locality::Lan);
        assert_eq!(l("http://172.32.1.1/v1"), Locality::Cloud);
        assert_eq!(l("http://169.254.3.4/v1"), Locality::Lan);
        assert_eq!(l("http://my-box.local:11434/v1"), Locality::Lan);
        assert_eq!(l("http://[fd12::1]/v1"), Locality::Lan);
        assert_eq!(l("https://api.openai.com/v1"), Locality::Cloud);
        assert_eq!(l("http://8.8.8.8/v1"), Locality::Cloud);
    }

    #[test]
    fn base_url_is_checked() {
        assert_eq!(
            normalize_base_url(" https://api.x.ai/v1/ ").as_deref(),
            Some("https://api.x.ai/v1")
        );
        assert_eq!(normalize_base_url("http://<host>:11434/v1"), None);
        assert_eq!(normalize_base_url("ftp://a.b"), None);
        assert_eq!(normalize_base_url("nonsense"), None);
    }
}
