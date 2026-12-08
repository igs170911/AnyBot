//! Unit tests for `static_files`.
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Write;

use axum::http::{HeaderValue, StatusCode, header};

use super::{Accept, Lookup, pick};
use crate::test_support::Client;

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    enc.write_all(data).unwrap();
    enc.finish().unwrap()
}

/// A fake embedded folder: `app.js` only compressed, `logo.png` as it is.
fn files() -> HashMap<&'static str, Vec<u8>> {
    HashMap::from([
        ("assets/app.js.br", b"BROTLI".to_vec()),
        ("assets/app.js.gz", gzip(b"console.log(1)")),
        ("assets/only.css.gz", gzip(b"a{}")),
        ("logo.png", b"PNG".to_vec()),
        ("sw.js", b"self".to_vec()),
    ])
}

fn get<'a>(map: &'a HashMap<&'static str, Vec<u8>>) -> impl Fn(&str) -> Lookup + 'a {
    |p: &str| {
        map.get(p).map(|d| {
            (
                Cow::Owned(d.clone()),
                "application/octet-stream".to_string(),
            )
        })
    }
}

fn accept(v: &str) -> Accept {
    Accept::parse(Some(&HeaderValue::from_str(v).unwrap()))
}

#[test]
fn accept_encoding_is_read_with_q_zero_as_no() {
    assert_eq!(
        accept("gzip, deflate, br, zstd"),
        Accept {
            br: true,
            gzip: true
        }
    );
    assert_eq!(
        accept("gzip;q=1.0, br;q=0"),
        Accept {
            br: false,
            gzip: true
        }
    );
    assert_eq!(
        accept("*"),
        Accept {
            br: true,
            gzip: true
        }
    );
    assert_eq!(accept("identity"), Accept::default());
    assert_eq!(Accept::parse(None), Accept::default());
}

#[test]
fn brotli_is_preferred_then_gzip() {
    let map = files();
    let br = pick("assets/app.js", accept("gzip, br"), get(&map)).unwrap();
    assert_eq!(br.encoding, Some("br"));
    assert_eq!(br.data.as_ref(), b"BROTLI");
    assert_eq!(br.content_type, "text/javascript");
    assert!(br.varies);
    let gz = pick("assets/app.js", accept("gzip"), get(&map)).unwrap();
    assert_eq!(gz.encoding, Some("gzip"));
    let css = pick("assets/only.css", accept("br"), get(&map)).unwrap();
    assert_eq!(css.encoding, None);
    assert_eq!(css.data.as_ref(), b"a{}");
    assert_eq!(css.content_type, "text/css");
}

#[test]
fn a_client_without_encodings_gets_the_gzip_copy_unpacked() {
    let map = files();
    let plain = pick("assets/app.js", Accept::default(), get(&map)).unwrap();
    assert_eq!(plain.encoding, None);
    assert_eq!(plain.data.as_ref(), b"console.log(1)");
}

#[test]
fn originals_are_sent_as_they_are() {
    let map = files();
    let png = pick("logo.png", accept("gzip, br"), get(&map)).unwrap();
    assert_eq!(png.encoding, None);
    assert!(!png.varies);
    let sw = pick("sw.js", accept("br"), get(&map)).unwrap();
    assert!(sw.content_type.contains("javascript"));
    assert!(pick("missing.js", accept("br"), get(&map)).is_none());
    assert!(pick("missing.woff2", accept("br"), get(&map)).is_none());
    assert!(pick("noext", accept("br"), get(&map)).is_none());
}

#[tokio::test]
async fn index_html_is_served() {
    let mut c = Client::fresh("static");
    let r = c.get("/").await;
    assert_eq!(r.status, StatusCode::OK);
}

#[tokio::test]
async fn compressed_assets_come_with_their_encoding() {
    // `web/dist` may be a placeholder in a fresh clone; check whatever script is embedded
    let Some(js) = super::WebAssets::iter().find(|p| p.ends_with(".js.br")) else {
        return;
    };
    let path = format!("/{}", js.trim_end_matches(".br"));
    let c = Client::fresh("static-br");
    let res = c.open(&path, &[("accept-encoding", "gzip, br")]).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()[header::CONTENT_ENCODING], "br");
    assert_eq!(res.headers()[header::VARY], "accept-encoding");
    let mut c = Client::fresh("static-plain");
    let plain = c.get(&path).await;
    assert_eq!(plain.status, StatusCode::OK);
    assert!(plain.headers.get(header::CONTENT_ENCODING).is_none());
    assert!(!plain.text.is_empty());
}

// These check the rules, not the built page: `web/dist` may be stale
// right after a merge, and the e2e checks the real files are served.
#[test]
fn manifest_and_worker_get_the_types_browsers_require() {
    assert_eq!(
        super::forced_type("manifest.webmanifest"),
        Some("application/manifest+json")
    );
    assert!(super::forced_type("sw.js").is_some_and(|t| t.contains("javascript")));
    assert_eq!(super::forced_type("icon-512.png"), None);
}

#[test]
fn worker_and_page_are_revalidated_hashed_assets_are_kept() {
    assert_eq!(super::cache_control("sw.js"), "no-cache");
    assert_eq!(super::cache_control("index.html"), "no-cache");
    assert!(super::cache_control("assets/index-abc.js").contains("immutable"));
    assert!(super::cache_control("fonts/gensen/gensen-400-01.woff2").contains("max-age=604800"));
}

#[tokio::test]
async fn unknown_path_is_404() {
    let mut c = Client::fresh("static404");
    assert_eq!(c.get("/nope.js").await.status, StatusCode::NOT_FOUND);
}
