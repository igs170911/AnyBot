//! The one place a skill is fetched over the network (NFR-skill-2): a GET that
//! never goes to this machine or an internal network, checks every redirect
//! again, reads at most so many bytes and waits at most 20 seconds.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use crate::error::{Error, Result};

/// Most redirects followed.
const MAX_REDIRECTS: usize = 5;
/// The longest a whole install waits.
pub const MAX_TIME: Duration = Duration::from_secs(20);

/// Whether `ip` is this machine or an internal network.
pub fn internal_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || (o[0] == 100 && (64..128).contains(&o[1]))
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
                || v6
                    .to_ipv4_mapped()
                    .is_some_and(|v4| internal_ip(IpAddr::V4(v4)))
        }
    }
}

/// Where skills are fetched from. The defaults are GitHub's; tests point it at a fake server.
#[derive(Debug, Clone)]
pub struct Remote {
    /// GitHub's API (`https://api.github.com`).
    pub api: String,
    /// Where raw files are served (`https://raw.githubusercontent.com`).
    pub raw: String,
    /// Fetch from this machine too (tests only).
    allow_local: bool,
    /// How long one install waits.
    pub limit: Duration,
}

impl Default for Remote {
    fn default() -> Self {
        Self {
            api: "https://api.github.com".to_owned(),
            raw: "https://raw.githubusercontent.com".to_owned(),
            allow_local: false,
            limit: MAX_TIME,
        }
    }
}

impl Remote {
    /// A fake GitHub on this machine, for tests.
    pub fn fake(base: &str) -> Self {
        Self {
            api: base.to_owned(),
            raw: base.to_owned(),
            allow_local: true,
            limit: MAX_TIME,
        }
    }

    async fn addrs(&self, url: &url::Url) -> Result<Vec<SocketAddr>> {
        let down = |why: &str| Error::bad("skill_remote_failed", &[("why", why)]);
        if !matches!(url.scheme(), "http" | "https") {
            return Err(Error::bad("skill_source_unknown", &[]));
        }
        let host = url.host_str().unwrap_or_default().trim_matches(['[', ']']);
        let port = url.port_or_known_default().unwrap_or(80);
        let found: Vec<SocketAddr> = tokio::net::lookup_host((host, port))
            .await
            .map_err(|e| down(&e.to_string()))?
            .collect();
        if found.is_empty() {
            return Err(down("no address"));
        }
        if !self.allow_local && found.iter().any(|a| internal_ip(a.ip())) {
            return Err(Error::bad("skill_remote_internal", &[]));
        }
        Ok(found)
    }

    /// The body at `url`, at most `max` bytes (more is refused). `api` asks for GitHub's JSON.
    pub async fn get(&self, url: &str, max: usize, api: bool) -> Result<Vec<u8>> {
        let down = |why: &str| Error::bad("skill_remote_failed", &[("why", why)]);
        let mut url = url::Url::parse(url).map_err(|_| Error::bad("skill_source_unknown", &[]))?;
        for _ in 0..=MAX_REDIRECTS {
            let addrs = self.addrs(&url).await?;
            let host = url.host_str().unwrap_or_default().to_owned();
            let client = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .user_agent("AnyBot")
                .resolve_to_addrs(&host, &addrs)
                .build()
                .map_err(|e| down(&e.to_string()))?;
            let accept = if api {
                "application/vnd.github+json"
            } else {
                "text/plain,*/*;q=0.5"
            };
            let mut resp = client
                .get(url.clone())
                .header("Accept", accept)
                .send()
                .await
                .map_err(|e| down(&e.to_string()))?;
            let status = resp.status();
            if status.is_redirection() {
                let to = resp
                    .headers()
                    .get("location")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|l| url.join(l).ok())
                    .ok_or_else(|| down(&status.to_string()))?;
                url = to;
                continue;
            }
            if status.as_u16() == 429
                || (status.as_u16() == 403
                    && resp
                        .headers()
                        .get("x-ratelimit-remaining")
                        .is_some_and(|v| v == "0"))
            {
                return Err(Error::bad("skill_github_limited", &[]));
            }
            if status.as_u16() == 404 {
                return Err(Error::bad("skill_remote_missing", &[]));
            }
            if !status.is_success() {
                return Err(down(&status.to_string()));
            }
            let mut body = Vec::new();
            while let Some(chunk) = resp.chunk().await.map_err(|e| down(&e.to_string()))? {
                body.extend_from_slice(&chunk);
                if body.len() > max {
                    return Err(crate::pack::too_big(1, body.len()));
                }
            }
            return Ok(body);
        }
        Err(down("too many redirects"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_machine_and_internal_networks_are_internal() {
        for ip in [
            "127.0.0.1",
            "10.0.0.5",
            "192.168.1.1",
            "169.254.169.254",
            "::1",
            "fd00::1",
        ] {
            assert!(internal_ip(ip.parse().unwrap()), "{ip}");
        }
        assert!(!internal_ip("8.8.8.8".parse().unwrap()));
    }

    #[tokio::test]
    async fn a_default_remote_never_reads_from_this_machine() {
        let e = Remote::default()
            .get("http://127.0.0.1:9/x", 10, false)
            .await
            .unwrap_err();
        assert_eq!(anybot_core::flat(&e.to_string()), "skill_remote_internal");
        let e = Remote::default()
            .get("ftp://example.com/x", 10, false)
            .await
            .unwrap_err();
        assert_eq!(anybot_core::flat(&e.to_string()), "skill_source_unknown");
    }
}
