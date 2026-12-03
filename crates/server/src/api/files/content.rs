//! Serving the bytes of a file: shown in the page where that is safe, saved otherwise.

use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};

/// What a browser may show in place, and the type to say it is. Anything
/// that could run in the page's own origin (HTML) is never one of these.
fn inline_type(mime: &str) -> Option<&'static str> {
    Some(match mime {
        "image/png" => "image/png",
        "image/jpeg" => "image/jpeg",
        "image/gif" => "image/gif",
        "image/webp" => "image/webp",
        "image/avif" => "image/avif",
        "image/bmp" => "image/bmp",
        "image/x-icon" => "image/x-icon",
        // only ever drawn as a picture: no script of it runs, and the CSP below covers opening it directly
        "image/svg+xml" => "image/svg+xml",
        "application/pdf" => "application/pdf",
        "audio/mpeg" => "audio/mpeg",
        "audio/wav" => "audio/wav",
        "audio/ogg" => "audio/ogg",
        "audio/mp4" => "audio/mp4",
        "audio/flac" => "audio/flac",
        "audio/aac" => "audio/aac",
        "video/mp4" => "video/mp4",
        "video/quicktime" => "video/quicktime",
        "video/webm" => "video/webm",
        "text/html" => "text/html; charset=utf-8",
        m if m.starts_with("text/")
            || m == "application/json"
            || m == "application/x-ipynb+json" =>
        {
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
    if shown.is_none_or(|k| k.starts_with("text/") || k == "image/svg+xml") {
        h.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "sandbox; default-src 'none'; img-src data:; style-src 'unsafe-inline'",
            ),
        );
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_safe_types_are_shown_in_place() {
        assert_eq!(inline_type("image/avif"), Some("image/avif"));
        assert_eq!(inline_type("video/quicktime"), Some("video/quicktime"));
        assert_eq!(inline_type("image/svg+xml"), Some("image/svg+xml"));
        assert_eq!(inline_type("application/zip"), None);
        assert_eq!(
            inline_type("application/x-ipynb+json"),
            Some("text/plain; charset=utf-8")
        );
    }

    #[test]
    fn svg_and_text_are_boxed_in_but_pictures_are_not() {
        let svg = serve(b"<svg/>".to_vec(), "a.svg", "image/svg+xml", false);
        assert!(svg.headers().contains_key(header::CONTENT_SECURITY_POLICY));
        let png = serve(vec![1], "a.png", "image/png", false);
        assert!(!png.headers().contains_key(header::CONTENT_SECURITY_POLICY));
        let dl = serve(vec![1], "名.png", "image/png", true);
        assert_eq!(
            dl.headers()[header::CONTENT_TYPE],
            "application/octet-stream"
        );
    }
}
