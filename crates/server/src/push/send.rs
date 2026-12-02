//! Posting one encrypted message to a push service.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anybot_store::PushSub;

use super::Vapid;
use super::crypto::{encrypt, unb64, vapid_header};

/// How long a push service keeps a message for a device that is offline.
const TTL_SECS: u32 = 24 * 3600;

/// What came of a send.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The push service took it.
    Sent,
    /// 404 or 410: the subscription no longer exists.
    Gone,
    /// Anything else (the message is dropped; the next one may work).
    Failed,
}

/// Sends messages; one HTTP client for all of them.
#[derive(Debug, Clone)]
pub(crate) struct Pusher {
    http: reqwest::Client,
}

impl Default for Pusher {
    fn default() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_default();
        Self { http }
    }
}

/// Endpoints of real push services are https; plain http is only for this machine (tests).
pub(crate) fn valid_endpoint(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    let host = rest.split(['/', ':', '?']).next().unwrap_or("");
    match scheme {
        "https" => !host.is_empty(),
        "http" => matches!(host, "127.0.0.1" | "localhost"),
        _ => false,
    }
}

/// `scheme://host[:port]` of an endpoint: the VAPID audience.
fn origin_of(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let authority = rest.split('/').next().unwrap_or(rest);
    format!("{scheme}://{authority}")
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Pusher {
    /// Encrypt `payload` for `sub` and post it. `topic` makes a newer message replace an older one.
    pub(crate) async fn send(
        &self,
        vapid: &Vapid,
        sub: &PushSub,
        payload: &[u8],
        topic: Option<&str>,
    ) -> Outcome {
        let (Some(ua), Some(auth)) = (unb64(&sub.p256dh), unb64(&sub.auth)) else {
            return Outcome::Gone;
        };
        let Ok(body) = encrypt(&ua, &auth, payload) else {
            return Outcome::Failed;
        };
        let Ok(authorization) = vapid_header(&vapid.secret, &origin_of(&sub.endpoint), now_secs())
        else {
            return Outcome::Failed;
        };
        let mut req = self
            .http
            .post(&sub.endpoint)
            .header("Authorization", authorization)
            .header("Content-Encoding", "aes128gcm")
            .header("Content-Type", "application/octet-stream")
            .header("TTL", TTL_SECS.to_string())
            .header("Urgency", "normal");
        if let Some(t) = topic {
            req = req.header("Topic", t);
        }
        match req.body(body).send().await {
            Ok(r) if r.status().is_success() => Outcome::Sent,
            Ok(r) if matches!(r.status().as_u16(), 404 | 410) => Outcome::Gone,
            _ => Outcome::Failed,
        }
    }
}

#[cfg(test)]
#[path = "send_tests.rs"]
mod tests;
