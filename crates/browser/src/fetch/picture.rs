//! Pictures from pages a Bot read: named for the answer, and fetched when a
//! person looks at it. Only a picture kept from a page can be fetched, so an
//! address made up in an answer (say, one that carries a secret out) never is.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use anybot_store::{Db, WebPicture};

use super::{MAX_REDIRECTS, MAX_TIME, WebFetch};
use crate::html::pictures::{Picture, choose};
use crate::pool::Browser;
use crate::words;

/// Most bytes of a picture.
const MAX_BYTES: usize = 8 * 1024 * 1024;
const ACCEPT: &str = "image/avif,image/webp,image/png,image/jpeg,image/gif;q=0.8";
/// What is shown: never SVG, which can carry a program.
const KINDS: &[&str] = &[
    "image/png",
    "image/jpeg",
    "image/webp",
    "image/gif",
    "image/avif",
];

/// The lines that name the pictures to the model; empty when there are none.
pub(super) async fn named(db: &Db, page: &str, found: Vec<(String, String)>) -> String {
    let mut lines = String::new();
    for Picture { url, alt } in choose(page, found) {
        let kept = WebPicture {
            url,
            page: page.to_owned(),
        };
        if let Ok(id) = db.keep_web_picture(kept).await {
            lines.push_str(&format!("\n![{alt}](/api/pictures/{id})"));
        }
    }
    if lines.is_empty() {
        return lines;
    }
    format!("\n{}{lines}", words::FETCH_PICTURES)
}

impl Browser {
    /// Let `web_fetch` name the pictures of a page for the answer. Only where the chat's own store
    /// is in use: a hand keeps its own, and the chat would not find them.
    #[must_use]
    pub fn with_pictures(self) -> Self {
        self.inner.pictures.store(true, Ordering::Relaxed);
        self
    }

    pub(crate) fn names_pictures(&self) -> bool {
        self.inner.pictures.load(Ordering::Relaxed)
    }
}

impl WebFetch {
    /// The bytes and type of a picture kept from a page; `None` when it cannot be shown.
    pub async fn picture(&self, p: &WebPicture) -> Option<(Vec<u8>, &'static str)> {
        tokio::time::timeout(MAX_TIME, self.get_picture(p))
            .await
            .ok()?
    }

    async fn get_picture(&self, p: &WebPicture) -> Option<(Vec<u8>, &'static str)> {
        let mut url = url::Url::parse(&p.url).ok()?;
        for _ in 0..=MAX_REDIRECTS {
            // every hop is checked: a public address may point inside the network
            let addrs = self.check(&url).await.ok()?;
            let ask = self.request(&url, &addrs, Arc::default(), ACCEPT).ok()?;
            let mut resp = ask.header("Referer", &p.page).send().await.ok()?;
            if resp.status().is_redirection() {
                let to = resp.headers().get("location")?.to_str().ok()?;
                url = url.join(to).ok()?;
                continue;
            }
            if !resp.status().is_success() {
                return None;
            }
            let said = resp.headers().get("content-type")?.to_str().ok()?;
            let said = said.split(';').next()?.trim().to_lowercase();
            let kind = *KINDS.iter().find(|k| **k == said)?;
            let mut body = Vec::new();
            while let Some(chunk) = resp.chunk().await.ok()? {
                body.extend_from_slice(&chunk);
                if body.len() > MAX_BYTES {
                    return None;
                }
            }
            return Some((body, kind));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use anybot_tools::test_support::{AllowAll, setup};
    use anybot_tools::{Tool, ToolContext};
    use serde_json::json;

    use super::super::tests::{Reply, serve};
    use super::*;

    fn route(path: &str, _port: u16, request: &str) -> Reply {
        let of = |k: &str, b: &[u8]| {
            let h = vec![("Content-Type".to_owned(), k.to_owned())];
            ("200 OK".to_owned(), h, b.to_vec())
        };
        let to = |l: &str| {
            let h = vec![("Location".to_owned(), l.to_owned())];
            ("302 Found".to_owned(), h, vec![])
        };
        match path {
            "/post" => of(
                "text/html",
                format!(
                    "<title>Lamps</title><p>{}</p><img src='/lamp.png' alt='A blue lamp'>",
                    "word ".repeat(60)
                )
                .as_bytes(),
            ),
            "/bare" => of("text/html", "word ".repeat(60).as_bytes()),
            "/lamp.png" => {
                assert!(request.to_lowercase().contains("referer:"));
                of("image/png", b"PNG")
            }
            "/moved.png" => to("/lamp.png"),
            "/inside.png" => to("http://169.254.169.254/latest/"),
            "/a.svg" => of("image/svg+xml", b"<svg/>"),
            "/big.png" => of("image/png", &vec![0; MAX_BYTES + 1]),
            _ => ("404 Not Found".into(), vec![], vec![]),
        }
    }

    async fn read(tool: &WebFetch, ctx: ToolContext, url: String) -> String {
        tool.run(json!({ "url": url }), ctx).await.text
    }

    // INV-pic-1
    #[tokio::test]
    async fn a_page_names_its_pictures_and_only_those_can_be_fetched() {
        let port = serve(route).await;
        let s = setup("fetch-pictures", 0).await;
        let gate = Arc::new(AllowAll);
        let browser = Browser::new(s.db.clone(), gate.clone());
        let at = |p: &str| format!("http://127.0.0.1:{port}{p}");
        let (ctx, _stop) = s.ctx("a");
        // a machine whose store is not the one the chat reads names none
        let quiet = WebFetch::new(gate.clone())
            .local()
            .with_browser(browser.clone());
        assert!(
            !read(&quiet, ctx.clone(), at("/post"))
                .await
                .contains("/api/")
        );
        let tool = WebFetch::new(gate)
            .local()
            .with_browser(browser.with_pictures());
        let text = read(&tool, ctx.clone(), at("/post")).await;
        let (_, rest) = text
            .split_once("![A blue lamp](/api/pictures/")
            .expect("named");
        let id = rest.split(')').next().unwrap();
        let kept = s.db.web_picture(id).await.unwrap().expect("kept");
        assert_eq!(kept.page, at("/post"));
        assert_eq!(
            tool.picture(&kept).await,
            Some((b"PNG".to_vec(), "image/png"))
        );
        // a page without pictures costs no extra words
        let bare = read(&tool, ctx, at("/bare")).await;
        assert!(!bare.contains(words::FETCH_PICTURES));
    }

    #[tokio::test]
    async fn what_is_not_a_plain_picture_from_the_web_is_not_shown() {
        let port = serve(route).await;
        let tool = WebFetch::new(Arc::new(AllowAll)).local();
        let of = |p: &str| WebPicture {
            url: format!("http://127.0.0.1:{port}{p}"),
            page: "https://a.test/".into(),
        };
        assert!(tool.picture(&of("/moved.png")).await.is_some());
        for p in ["/a.svg", "/big.png", "/post", "/none"] {
            assert_eq!(tool.picture(&of(p)).await, None, "{p}");
        }
        let strict = WebFetch::new(Arc::new(AllowAll));
        assert_eq!(strict.picture(&of("/lamp.png")).await, None);
        assert_eq!(strict.picture(&of("/inside.png")).await, None);
    }
}
