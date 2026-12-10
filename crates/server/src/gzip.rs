//! Gzip for the API's larger JSON answers (a page of a long conversation), when the client takes
//! it: the web page itself is embedded pre-compressed, see `static_files`.

use std::io::Write;

use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use flate2::Compression;
use flate2::write::GzEncoder;

use crate::static_files::Accept;

/// Answers smaller than this are sent as they are: packing them saves next to nothing.
const SMALLEST: usize = 16 * 1024;
/// The largest JSON answer read whole to pack it.
const LARGEST: usize = 64 * 1024 * 1024;

/// Middleware: pack a JSON answer of at least [`SMALLEST`] bytes with gzip when the request
/// accepts it. Streams (server-sent events) and files are left alone.
pub async fn json(req: Request, next: Next) -> Response {
    let takes = Accept::parse(req.headers().get(header::ACCEPT_ENCODING)).gzip;
    let res = next.run(req).await;
    if !takes || !is_json(&res) || res.headers().contains_key(header::CONTENT_ENCODING) {
        return res;
    }
    let (mut parts, body) = res.into_parts();
    let Ok(bytes) = to_bytes(body, LARGEST).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let Some(packed) = (bytes.len() >= SMALLEST).then(|| pack(&bytes)).flatten() else {
        return Response::from_parts(parts, Body::from(bytes));
    };
    parts.headers.remove(header::CONTENT_LENGTH);
    parts
        .headers
        .insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
    parts
        .headers
        .append(header::VARY, HeaderValue::from_static("accept-encoding"));
    Response::from_parts(parts, Body::from(packed))
}

fn is_json(res: &Response) -> bool {
    res.headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/json"))
}

fn pack(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut enc = GzEncoder::new(Vec::with_capacity(bytes.len() / 4), Compression::fast());
    enc.write_all(bytes).ok()?;
    enc.finish().ok()
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use axum::Router;
    use axum::routing::get;
    use flate2::read::GzDecoder;
    use tower::ServiceExt;

    use super::*;

    fn app() -> Router {
        Router::new()
            .route("/big", get(|| async { axum::Json("字".repeat(20_000)) }))
            .route("/small", get(|| async { axum::Json("hi") }))
            .route("/text", get(|| async { "字".repeat(20_000) }))
            .layer(axum::middleware::from_fn(json))
    }

    async fn ask(path: &str, accept: Option<&str>) -> Response {
        let mut req = Request::builder().uri(path);
        if let Some(a) = accept {
            req = req.header(header::ACCEPT_ENCODING, a);
        }
        app()
            .oneshot(req.body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn a_big_json_answer_is_packed_and_unpacks_to_the_same() {
        let res = ask("/big", Some("gzip, br")).await;
        assert_eq!(res.headers()[header::CONTENT_ENCODING], "gzip");
        let packed = to_bytes(res.into_body(), LARGEST).await.unwrap();
        let mut out = String::new();
        GzDecoder::new(&packed[..])
            .read_to_string(&mut out)
            .unwrap();
        assert_eq!(out, format!("\"{}\"", "字".repeat(20_000)));
        assert!(packed.len() < 2000, "{}", packed.len());
    }

    #[tokio::test]
    async fn small_answers_other_types_and_clients_without_gzip_are_left_alone() {
        for (path, accept) in [
            ("/small", Some("gzip")),
            ("/text", Some("gzip")),
            ("/big", None),
            ("/big", Some("gzip;q=0")),
        ] {
            let res = ask(path, accept).await;
            assert!(
                !res.headers().contains_key(header::CONTENT_ENCODING),
                "{path} {accept:?}"
            );
        }
    }
}
