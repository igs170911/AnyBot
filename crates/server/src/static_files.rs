//! Serving the web page that is embedded in the binary.
//!
//! Text assets are embedded pre-compressed (`name.br`, `name.gz`, made by
//! `web/scripts/compress.mjs`) without the original: the browser gets the
//! encoding it accepts, and a client that accepts neither gets the gzip copy
//! unpacked here.

use std::borrow::Cow;
use std::io::Read;

use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
struct WebAssets;

/// Router fallback: the embedded file for the path, or 404.
pub async fn static_file(headers: HeaderMap, uri: Uri) -> Response {
    let path = match uri.path().trim_start_matches('/') {
        "" => "index.html",
        p => p,
    };
    let accept = Accept::parse(headers.get(header::ACCEPT_ENCODING));
    let lookup = |p: &str| WebAssets::get(p).map(|f| (f.data, f.metadata.mimetype().to_string()));
    match pick(path, accept, lookup) {
        Some(found) => respond(path, found),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

fn respond(path: &str, found: Found) -> Response {
    let mut res = (
        [
            (header::CONTENT_TYPE, found.content_type),
            (header::CACHE_CONTROL, cache_control(path).to_string()),
        ],
        found.data.into_owned(),
    )
        .into_response();
    // only AnyBot itself may show its pages inside a frame
    res.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("frame-ancestors 'self'"),
    );
    if found.varies {
        res.headers_mut()
            .insert(header::VARY, HeaderValue::from_static("accept-encoding"));
    }
    if let Some(enc) = found.encoding {
        res.headers_mut()
            .insert(header::CONTENT_ENCODING, HeaderValue::from_static(enc));
    }
    res
}

/// Which encodings the client takes (`q=0` means no).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Accept {
    br: bool,
    pub(crate) gzip: bool,
}

impl Accept {
    pub(crate) fn parse(value: Option<&HeaderValue>) -> Self {
        let mut out = Self::default();
        let Some(text) = value.and_then(|v| v.to_str().ok()) else {
            return out;
        };
        for item in text.split(',') {
            let mut parts = item.split(';').map(str::trim);
            let name = parts.next().unwrap_or("").to_ascii_lowercase();
            let refused = parts.any(|p| {
                p.strip_prefix("q=")
                    .and_then(|q| q.parse::<f32>().ok())
                    .is_some_and(|q| q <= 0.0)
            });
            match name.as_str() {
                "br" => out.br = !refused,
                "gzip" => out.gzip = !refused,
                "*" => {
                    out.br |= !refused;
                    out.gzip |= !refused;
                }
                _ => {}
            }
        }
        out
    }
}

/// What to send for a path.
#[derive(Debug)]
struct Found {
    data: Cow<'static, [u8]>,
    content_type: String,
    encoding: Option<&'static str>,
    /// The answer depends on Accept-Encoding (a pre-compressed asset).
    varies: bool,
}

type Lookup = Option<(Cow<'static, [u8]>, String)>;

/// The original if it is embedded; else the best pre-compressed copy, or the
/// gzip copy unpacked when the client takes no encoding we have.
fn pick(path: &str, accept: Accept, get: impl Fn(&str) -> Lookup) -> Option<Found> {
    if let Some((data, guessed)) = get(path) {
        let content_type = forced_type(path).map_or(guessed, str::to_string);
        return Some(Found {
            data,
            content_type,
            encoding: None,
            varies: false,
        });
    }
    let content_type = text_type(path)?.to_string();
    let found = |data, encoding| Found {
        data,
        content_type: content_type.clone(),
        encoding,
        varies: true,
    };
    if accept.br
        && let Some((data, _)) = get(&format!("{path}.br"))
    {
        return Some(found(data, Some("br")));
    }
    let (gz, _) = get(&format!("{path}.gz"))?;
    if accept.gzip {
        return Some(found(gz, Some("gzip")));
    }
    let mut plain = Vec::new();
    flate2::read::GzDecoder::new(gz.as_ref())
        .read_to_end(&mut plain)
        .ok()?;
    Some(found(Cow::Owned(plain), None))
}

/// Types of the text assets that are only embedded compressed.
fn text_type(path: &str) -> Option<&'static str> {
    let ext = path.rsplit_once('.')?.1;
    Some(match ext {
        "js" | "mjs" => "text/javascript",
        "css" => "text/css",
        "html" => "text/html",
        "svg" => "image/svg+xml",
        "json" => "application/json",
        "txt" => "text/plain",
        _ => return None,
    })
}

/// Types browsers require for the app manifest and the service worker.
fn forced_type(path: &str) -> Option<&'static str> {
    match path {
        "manifest.webmanifest" => Some("application/manifest+json"),
        "sw.js" => Some("text/javascript; charset=utf-8"),
        _ => None,
    }
}

/// The worker script and the page must always be revalidated, or an update
/// would never reach a device that already has the app; hashed assets never change.
fn cache_control(path: &str) -> &'static str {
    if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else if path.starts_with("fonts/") {
        // font slices keep their names; a week is long enough, and the worker keeps them anyway
        "public, max-age=604800"
    } else {
        "no-cache"
    }
}

#[cfg(test)]
#[path = "static_files_tests.rs"]
mod tests;
