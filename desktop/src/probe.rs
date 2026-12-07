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
            Err(e) if at.scheme() == "https" && port_open(&at) => return https_failed(&at, &e),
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

/// The https at `at` answered but the request failed. A certificate this computer does not trust is what
/// trusting AnyBot's root fixes; anything else (the port speaks no TLS: the host's https is off) is not, and
/// asking for the password again would only go round in circles: then the same port's http is tried.
fn https_failed(at: &Url, e: &ureq::Error) -> Probe {
    if untrusted_certificate(e) {
        return Probe::Untrusted(at.clone());
    }
    let mut plain = at.clone();
    let port = at.port_or_known_default();
    if plain.set_scheme("http").is_err() || plain.set_port(port).is_err() {
        return Probe::Untrusted(at.clone());
    }
    match probe(&plain) {
        found @ (Probe::Ready(_) | Probe::NotAnybot) => found,
        _ => Probe::Untrusted(at.clone()),
    }
}

/// Whether `e` is a certificate this computer does not trust (as an error of its own, or inside the
/// connection's io error, which is how a failed handshake usually comes back).
fn untrusted_certificate(e: &ureq::Error) -> bool {
    let is_cert = |r: &rustls::Error| matches!(r, rustls::Error::InvalidCertificate(_));
    match e {
        ureq::Error::Rustls(r) => is_cert(r),
        ureq::Error::Io(io) => io
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<rustls::Error>())
            .is_some_and(is_cert),
        _ => false,
    }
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
    fn an_https_address_of_a_host_without_https_opens_its_http() {
        // the host's https is off: the port speaks plain http, so trusting a root would change nothing
        // (it asked for the password over and over); the same port's http is the AnyBot
        let fake = Fake::start(|_| (200, STATE.to_owned()));
        let mut url = fake.url();
        url.set_scheme("https").unwrap();
        assert_eq!(probe(&url), Probe::Ready(fake.url()));
        let other = Fake::start(|_| (200, "<html>hello</html>".to_owned()));
        let mut url = other.url();
        url.set_scheme("https").unwrap();
        assert_eq!(probe(&url), Probe::NotAnybot);
        let mut closed = Fake::closed_port();
        closed.set_scheme("https").unwrap();
        assert_eq!(probe(&closed), Probe::Unreachable);
    }

    #[test]
    fn only_a_certificate_not_trusted_here_asks_to_trust_the_root() {
        let cert = || rustls::Error::InvalidCertificate(rustls::CertificateError::UnknownIssuer);
        assert!(untrusted_certificate(&ureq::Error::Rustls(cert())));
        let wrapped = std::io::Error::new(std::io::ErrorKind::InvalidData, cert());
        assert!(untrusted_certificate(&ureq::Error::Io(wrapped)));
        let eof = std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "Peer disconnected");
        assert!(!untrusted_certificate(&ureq::Error::Io(eof)));
        assert!(!untrusted_certificate(&ureq::Error::Rustls(
            rustls::Error::InvalidMessage(rustls::InvalidMessage::InvalidContentType)
        )));
    }
}
