//! Serving the bytes of a file: shown in the page where that is safe, saved otherwise.

use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};

/// What a browser may show in place, and the type to say it is. Anything
/// that could run (HTML in the page's own origin, SVG) is never one of these.
fn inline_type(mime: &str) -> Option<&'static str> {
    Some(match mime {
        "image/png" => "image/png",
        "image/jpeg" => "image/jpeg",
        "image/gif" => "image/gif",
        "image/webp" => "image/webp",
        "application/pdf" => "application/pdf",
        "audio/mpeg" => "audio/mpeg",
        "audio/wav" => "audio/wav",
        "audio/ogg" => "audio/ogg",
        "audio/mp4" => "audio/mp4",
        "audio/flac" => "audio/flac",
        "video/mp4" => "video/mp4",
        "video/webm" => "video/webm",
        "text/html" => "text/html; charset=utf-8",
        m if m.starts_with("text/") || m == "application/json" || m == "image/svg+xml" => {
            "text/plain; charset=utf-8"
        }
        _ => return None,
    })
}

/// `attachment; filename*=UTF-8''…` of a name.
fn disposition(name: &str) -> String {
    let mut out = String::new();
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    format!("attachment; filename*=UTF-8''{out}")
}

/// The bytes as an answer. `download` forces a save; a type the page cannot
/// show is saved too. A page of HTML gets a sandbox that has no origin and
/// no way out, so what it runs can neither read the login nor call out.
pub fn serve(data: Vec<u8>, name: &str, mime: &str, download: bool) -> Response {
    let shown = if download { None } else { inline_type(mime) };
    let mut res = (StatusCode::OK, data).into_response();
    let h = res.headers_mut();
    let kind = shown.unwrap_or("application/octet-stream");
    if let Ok(v) = HeaderValue::from_str(kind) {
        h.insert(header::CONTENT_TYPE, v);
    }
    if shown.is_none()
        && let Ok(v) = HeaderValue::from_str(&disposition(name))
    {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    // pictures, PDFs and media are shown by the browser itself, which a
    // sandbox would stop; anything else gets no origin and no way out
    if shown.is_none_or(|k| k.starts_with("text/")) {
        h.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "sandbox; default-src 'none'; img-src data:; style-src 'unsafe-inline'",
            ),
        );
    }
    res
}
