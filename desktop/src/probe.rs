//! Before remembering or opening a host: is it there, is it an AnyBot, does this computer trust its https.

use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use tauri::Url;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig};

use crate::host::origin;

const WAIT: Duration = Duration::from_secs(5);
/// http → https is one hop; a few more allow a proxy in front.
const HOPS: usize = 4;

/// What trying a host found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Probe {
    /// An AnyBot answers at this origin (after following http → https).
    Ready(Url),
    /// Something answers, but not AnyBot.
    NotAnybot,
    /// Nothing answers there.
    Unreachable,
    /// The https port answers but this computer does not trust its certificate:
    /// the AnyBot root (#246) has not been trusted here yet.
    Untrusted(Url),
}

fn agent() -> Agent {
    Agent::config_builder()
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(WAIT))
        .tls_config(
            TlsConfig::builder()
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

/// Try `start`: follow redirects by hand (so a failed https hop is still known),
/// and ask `/api/auth/state`, which only AnyBot answers with `password_set`.
pub fn probe(start: &Url) -> Probe {
    let agent = agent();
    let mut at = start.clone();
    for _ in 0..HOPS {
        let Ok(ask) = at.join("api/auth/state") else {
            return Probe::NotAnybot;
        };
        let mut res = match agent.get(ask.as_str()).call() {
            Ok(res) => res,
            Err(_) if at.scheme() == "https" && port_open(&at) => return Probe::Untrusted(at),
            Err(_) => return Probe::Unreachable,
        };
        if res.status().is_redirection() {
            let next = res
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .and_then(|l| ask.join(l).ok())
                .and_then(|u| origin(&u));
            match next {
                Some(n) => at = n,
                None => return Probe::NotAnybot,
            }
            continue;
        }
        let body = res.body_mut().read_to_string().unwrap_or_default();
        return if is_anybot(res.status().as_u16(), &body) {
            Probe::Ready(at)
        } else {
            Probe::NotAnybot
        };
    }
    Probe::NotAnybot
}

fn is_anybot(status: u16, body: &str) -> bool {
    status == 200
        && serde_json::from_str::<serde_json::Value>(body).is_ok_and(|v| {
            v.get("password_set")
                .is_some_and(serde_json::Value::is_boolean)
        })
}

/// Does anything listen on `url`'s host and port (so a failed request was the certificate)?
fn port_open(url: &Url) -> bool {
    let (Some(host), Some(port)) = (url.host_str(), url.port_or_known_default()) else {
        return false;
    };
    let Ok(addrs) = (host, port).to_socket_addrs() else {
        return false;
    };
    addrs
        .into_iter()
        .any(|a| TcpStream::connect_timeout(&a, WAIT).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::Fake;

    const STATE: &str = r#"{"password_set":true,"logged_in":false}"#;

    #[test]
    fn an_anybot_is_ready_at_its_own_origin() {
        let fake = Fake::start(|_| (200, STATE.to_owned()));
        assert_eq!(probe(&fake.url()), Probe::Ready(fake.url()));
        assert_eq!(fake.paths(), ["/api/auth/state"]);
    }

    #[test]
    fn a_redirect_is_followed_to_the_new_origin() {
        let target = Fake::start(|_| (200, STATE.to_owned()));
        let to = target.url();
        let first = Fake::start(move |_| (308, format!("{to}api/auth/state")));
        assert_eq!(probe(&first.url()), Probe::Ready(target.url()));
    }

    #[test]
    fn another_web_server_is_not_an_anybot() {
        let fake = Fake::start(|_| (200, "<html>hello</html>".to_owned()));
        assert_eq!(probe(&fake.url()), Probe::NotAnybot);
        let missing = Fake::start(|_| (404, "{}".to_owned()));
        assert_eq!(probe(&missing.url()), Probe::NotAnybot);
        let looping = Fake::start(|_| (302, "/again".to_owned()));
        assert_eq!(probe(&looping.url()), Probe::NotAnybot);
    }

    #[test]
    fn nothing_listening_is_unreachable() {
        let url = Fake::closed_port();
        assert_eq!(probe(&url), Probe::Unreachable);
    }

    #[test]
    fn an_https_port_that_fails_the_handshake_is_untrusted() {
        // speaks plain http on the https URL: the TLS handshake fails but the port is open
        let fake = Fake::start(|_| (200, STATE.to_owned()));
        let mut url = fake.url();
        url.set_scheme("https").unwrap();
        assert_eq!(probe(&url), Probe::Untrusted(url.clone()));
        let mut closed = Fake::closed_port();
        closed.set_scheme("https").unwrap();
        assert_eq!(probe(&closed), Probe::Unreachable);
    }
}
