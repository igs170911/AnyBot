//! Public downloads of the root certificate, so a device can trust it before it trusts https.

use anybot_core::{Lang, text};
use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use sha2::{Digest, Sha256};

use super::certs::{der_of_root, root_pem};
use crate::state::AppState;

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/anybot-root.cer", get(cer))
        .route("/anybot-root.pem", get(pem))
        .route("/anybot-root.mobileconfig", get(mobileconfig))
}

/// `name` (any language) as the `filename*` form of Content-Disposition.
fn disposition(name: &str) -> String {
    let encoded: String = name
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    format!("attachment; filename=\"AnyBot-root\"; filename*=UTF-8''{encoded}")
}

fn download(kind: &'static str, name: &str, body: Vec<u8>) -> Response {
    (
        [
            (header::CONTENT_TYPE, kind.to_owned()),
            (header::CONTENT_DISPOSITION, disposition(name)),
            (header::CACHE_CONTROL, "no-store".to_owned()),
        ],
        body,
    )
        .into_response()
}

/// The language a download is written in: English only when the browser asks for it first.
pub(crate) fn lang_of(headers: &HeaderMap) -> Lang {
    let first = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .trim_start();
    if first.len() >= 2 && first[..2].eq_ignore_ascii_case("en") {
        Lang::En
    } else {
        Lang::ZhTw
    }
}

fn not_ready(lang: Lang) -> Response {
    (
        StatusCode::NOT_FOUND,
        text(lang, "tls.not_ready").to_owned(),
    )
        .into_response()
}

async fn root(state: &AppState) -> Option<String> {
    root_pem(state.db()).await.ok().flatten()
}

async fn cer(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let lang = lang_of(&headers);
    let der = root(&state).await.and_then(|p| der_of_root(&p).ok());
    match der {
        Some(d) => download(
            "application/x-x509-ca-cert",
            &format!("{}.cer", text(lang, "tls.file_name")),
            d,
        ),
        None => not_ready(lang),
    }
}

async fn pem(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let lang = lang_of(&headers);
    match root(&state).await {
        Some(p) => download(
            "application/x-pem-file",
            &format!("{}.pem", text(lang, "tls.file_name")),
            p.into_bytes(),
        ),
        None => not_ready(lang),
    }
}

async fn mobileconfig(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let lang = lang_of(&headers);
    let pem = root(&state).await;
    let der = pem.as_deref().and_then(|p| der_of_root(p).ok());
    match (pem, der) {
        (Some(p), Some(d)) => download(
            "application/x-apple-aspen-config",
            "AnyBot.mobileconfig",
            profile(&p, &d, lang).into_bytes(),
        ),
        _ => not_ready(lang),
    }
}

/// An id derived from the certificate, so the same root always makes the same profile.
fn uuid_of(der: &[u8], label: &str) -> String {
    let mut h = Sha256::new();
    h.update(label.as_bytes());
    h.update(der);
    let b = h.finalize();
    let x = |r: std::ops::Range<usize>| b[r].iter().map(|v| format!("{v:02X}")).collect::<String>();
    format!(
        "{}-{}-4{}-A{}-{}",
        x(0..4),
        x(4..6),
        &x(6..8)[1..],
        &x(8..10)[1..],
        x(10..16)
    )
}

/// The configuration profile that installs `der` as a root certificate: iPhone, iPad and
/// Mac (system-wide on a Mac, so it is trusted for every browser that uses the system).
fn profile(pem: &str, der: &[u8], lang: Lang) -> String {
    use std::fmt::Write;
    let mut data = String::new();
    let body: String = pem.lines().filter(|l| !l.starts_with("-----")).collect();
    for chunk in body.as_bytes().chunks(52) {
        let _ = write!(data, "\n\t\t\t\t{}", String::from_utf8_lossy(chunk));
    }
    let (outer, inner) = (uuid_of(der, "profile"), uuid_of(der, "root"));
    let (description, display) = (
        text(lang, "tls.profile_description"),
        text(lang, "tls.profile_name"),
    );
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\
\t<key>PayloadContent</key>\n\t<array>\n\t\t<dict>\n\
\t\t\t<key>PayloadCertificateFileName</key>\n\t\t\t<string>AnyBot-root.cer</string>\n\
\t\t\t<key>PayloadContent</key>\n\t\t\t<data>{data}\n\t\t\t</data>\n\
\t\t\t<key>PayloadDescription</key>\n\t\t\t<string>{description}</string>\n\
\t\t\t<key>PayloadDisplayName</key>\n\t\t\t<string>{display}</string>\n\
\t\t\t<key>PayloadIdentifier</key>\n\t\t\t<string>app.anybot.root.cert.{inner}</string>\n\
\t\t\t<key>PayloadType</key>\n\t\t\t<string>com.apple.security.root</string>\n\
\t\t\t<key>PayloadUUID</key>\n\t\t\t<string>{inner}</string>\n\
\t\t\t<key>PayloadVersion</key>\n\t\t\t<integer>1</integer>\n\
\t\t</dict>\n\t</array>\n\
\t<key>PayloadDisplayName</key>\n\t<string>AnyBot</string>\n\
\t<key>PayloadIdentifier</key>\n\t<string>app.anybot.root.{outer}</string>\n\
\t<key>PayloadRemovalDisallowed</key>\n\t<false/>\n\
\t<key>PayloadScope</key>\n\t<string>System</string>\n\
\t<key>PayloadType</key>\n\t<string>Configuration</string>\n\
\t<key>PayloadUUID</key>\n\t<string>{outer}</string>\n\
\t<key>PayloadVersion</key>\n\t<integer>1</integer>\n\
</dict>\n</plist>\n"
    )
}

#[cfg(test)]
#[path = "downloads_tests.rs"]
mod tests;
