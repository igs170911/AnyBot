//! Reading a public page without a Bot: what a workflow that watches a page
//! looks at. No cookies and nobody's browser; the same limits as `web_fetch`.

use super::{Fence, MAX_TIME, WebFetch, alone, is_thin};

/// Why a page could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// The site answered with this status.
    Status(u16),
    /// The page moved to this address on another site.
    Moved(String),
    /// The page has no words until its scripts run in a browser.
    Empty,
    /// No public page answered there, or it is not text.
    Unreachable,
}

impl WebFetch {
    /// The page in a browser of its own; `None` when there is none here.
    async fn look_alone(&self, url: &str) -> Option<Result<String, String>> {
        let fence = Fence {
            site: alone::site(&url::Url::parse(url).ok()?),
            allow_local: self.allow_local,
        };
        alone::look(self.browser.as_ref()?, self.gate.clone(), url, fence).await
    }

    /// The words the public page at `url` shows, one line per piece of text.
    /// One that refuses a program, or is empty until its scripts run, is read
    /// in a browser of its own, signed in nowhere.
    pub async fn look(&self, url: &str) -> Result<String, Unread> {
        let got = tokio::time::timeout(MAX_TIME, self.get(url, None)).await;
        let retry = match &got {
            Ok(Ok(page)) => is_thin(page),
            Ok(Err(miss)) => miss.browser_may_help(),
            Err(_) => false,
        };
        let alone = if retry {
            self.look_alone(url).await
        } else {
            None
        };
        match alone {
            Some(Ok(text)) if !text.trim().is_empty() => return Ok(text),
            // the few words there are without its scripts are not the page: taken for it, they would look like a change
            Some(Err(_)) if matches!(&got, Ok(Ok(p)) if !p.text.trim().is_empty()) => {
                return Err(Unread::Unreachable);
            }
            _ => {}
        }
        match got {
            Err(_) => Err(Unread::Unreachable),
            Ok(Ok(page)) if page.text.trim().is_empty() => Err(Unread::Empty),
            Ok(Ok(page)) => Ok(page.text),
            Ok(Err(miss)) => Err(match (miss.status, miss.moved) {
                (Some(code), _) => Unread::Status(code),
                (None, Some(to)) => Unread::Moved(to),
                (None, None) => Unread::Unreachable,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use anybot_tools::test_support::AllowAll;

    use super::super::tests::{Reply, serve};
    use super::*;

    fn route(path: &str, port: u16, request: &str) -> Reply {
        let html = |b: &str| {
            let h = vec![("Content-Type".to_owned(), "text/html".to_owned())];
            ("200 OK".to_owned(), h, b.as_bytes().to_vec())
        };
        let to = |l: String| {
            (
                "302 Found".to_owned(),
                vec![("Location".to_owned(), l)],
                vec![],
            )
        };
        match path {
            "/item" => html("<h1>Lamp</h1><p>NT$990</p>"),
            "/script" => html("<div id=app></div><script>go()</script>"),
            "/moved" => to("/item".into()),
            "/away" => to(format!("http://localhost:{port}/item")),
            "/cookie" => {
                assert!(!request.to_lowercase().contains("cookie:"));
                html("ok")
            }
            _ => ("403 Forbidden".into(), vec![], vec![]),
        }
    }

    #[tokio::test]
    async fn a_page_is_read_without_a_bot_and_says_why_when_it_is_not() {
        let port = serve(route).await;
        let f = WebFetch::new(Arc::new(AllowAll)).local();
        let at = |p: &str| format!("http://127.0.0.1:{port}{p}");
        let page = f.look(&at("/item")).await.unwrap();
        assert_eq!(
            page.split_whitespace().collect::<Vec<_>>(),
            ["Lamp", "NT$990"]
        );
        assert!(f.look(&at("/moved")).await.unwrap().contains("Lamp"));
        assert!(f.look(&at("/cookie")).await.is_ok());
        assert_eq!(f.look(&at("/script")).await, Err(Unread::Empty));
        assert_eq!(f.look(&at("/no")).await, Err(Unread::Status(403)));
        let away = format!("http://localhost:{port}/item");
        assert_eq!(f.look(&at("/away")).await, Err(Unread::Moved(away)));
        assert_eq!(f.look("not an address").await, Err(Unread::Unreachable));
    }

    #[tokio::test]
    async fn addresses_inside_the_network_are_never_read() {
        let port = serve(route).await;
        let f = WebFetch::new(Arc::new(AllowAll));
        let got = f.look(&format!("http://127.0.0.1:{port}/item")).await;
        assert_eq!(got, Err(Unread::Unreachable));
    }
}
