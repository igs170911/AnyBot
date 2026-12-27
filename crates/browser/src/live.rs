//! The live view of a Bot's tab (FR-br-13, NFR-br-2): JPEG frames from the tab's screencast,
//! sent only while somebody watches.

use std::time::Duration;

use serde_json::json;
use tokio::sync::broadcast;

use crate::cdp::Event;
use crate::error::Result;
use crate::page::Page;
use crate::pool::Browser;

/// One picture of the tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The JPEG, base64 encoded.
    pub data: String,
    /// Width of the page in CSS pixels.
    pub width: u32,
    /// Height of the page in CSS pixels.
    pub height: u32,
}

/// A running screencast of one tab; it stops when this is dropped and no one else watches the tab.
pub struct Screencast {
    browser: Browser,
    page: Page,
    events: broadcast::Receiver<Event>,
    sent: bool,
}

impl std::fmt::Debug for Screencast {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Screencast")
            .field("tab", &self.page.tab)
            .finish()
    }
}

fn number(v: &serde_json::Value, key: &str) -> u32 {
    v.get(key)
        .and_then(serde_json::Value::as_f64)
        .map_or(0, |n| n.max(0.0).round() as u32)
}

impl Screencast {
    /// The next frame, waiting up to `wait`; `None` when nothing came (a still page sends nothing) or the browser is gone.
    pub async fn next(&mut self, wait: Duration) -> Option<Frame> {
        let frame = self.next_frame(wait).await;
        if frame.is_some() {
            self.sent = true;
            return frame;
        }
        // a page that does not change sends nothing: the first picture is taken by hand
        if self.sent {
            return None;
        }
        let shot = self
            .page
            .cmd(
                "Page.captureScreenshot",
                json!({ "format": "jpeg", "quality": 60 }),
            )
            .await
            .ok()?;
        let data = shot.get("data")?.as_str()?.to_owned();
        self.sent = true;
        let size = self
            .page
            .cmd("Page.getLayoutMetrics", json!({}))
            .await
            .unwrap_or_default();
        let css = size.get("cssVisualViewport").cloned().unwrap_or_default();
        Some(Frame {
            data,
            width: number(&css, "clientWidth"),
            height: number(&css, "clientHeight"),
        })
    }

    async fn next_frame(&mut self, wait: Duration) -> Option<Frame> {
        let end = tokio::time::Instant::now() + wait;
        loop {
            let ev = match tokio::time::timeout_at(end, self.events.recv()).await {
                Ok(Ok(ev)) => ev,
                Ok(Err(broadcast::error::RecvError::Lagged(_))) => continue,
                Ok(Err(_)) | Err(_) => return None,
            };
            if ev.method != "Page.screencastFrame"
                || ev.session.as_deref() != Some(self.page.tab.session.as_str())
            {
                continue;
            }
            let Some(data) = ev.params.get("data").and_then(|d| d.as_str()) else {
                continue;
            };
            let ack = ev.params.get("sessionId").cloned().unwrap_or_default();
            // a frame is only followed by the next one after it is acknowledged
            let _ = self
                .page
                .cmd("Page.screencastFrameAck", json!({ "sessionId": ack }))
                .await;
            let meta = ev.params.get("metadata").cloned().unwrap_or_default();
            return Some(Frame {
                data: data.to_owned(),
                width: number(&meta, "deviceWidth"),
                height: number(&meta, "deviceHeight"),
            });
        }
    }

    /// The tab being watched.
    pub fn page(&self) -> &Page {
        &self.page
    }
}

impl Drop for Screencast {
    fn drop(&mut self) {
        let (browser, page) = (self.browser.clone(), self.page.clone());
        if let Ok(rt) = tokio::runtime::Handle::try_current() {
            rt.spawn(async move { browser.stop_watching(&page).await });
        }
    }
}

async fn start(page: &Page) -> Result<()> {
    page.cmd(
        "Page.startScreencast",
        json!({ "format": "jpeg", "quality": 70, "maxWidth": 1280, "maxHeight": 1280, "everyNthFrame": 1 }),
    )
    .await
    .map(|_| ())
}

impl Browser {
    /// The tab the Bot works in for `thread_id` now: the one its turn used last.
    pub async fn live_page(&self, thread_id: i64) -> Option<Page> {
        self.page_of_thread(thread_id).await
    }

    /// Start (or join) the screencast of `page`.
    pub async fn watch(&self, page: &Page) -> Result<Screencast> {
        let first = self.count_viewer(&page.tab.target_id, 1) == 1;
        let events = page.cdp.subscribe();
        if first && let Err(e) = start(page).await {
            self.count_viewer(&page.tab.target_id, -1);
            return Err(e);
        }
        Ok(Screencast {
            browser: self.clone(),
            page: page.clone(),
            events,
            sent: false,
        })
    }

    /// How many are watching `page` now.
    pub fn watchers(&self, page: &Page) -> usize {
        self.count_viewer(&page.tab.target_id, 0)
    }

    async fn stop_watching(&self, page: &Page) {
        if self.count_viewer(&page.tab.target_id, -1) == 0 {
            let _ = page.cmd("Page.stopScreencast", json!({})).await;
        }
    }
}

/// A step handed to the person on the Bot's own page (#670) is watched through the page's text.
impl anybot_tools::BrowserPage for Browser {
    fn text(&self, thread_id: i64) -> anybot_tools::BoxFuture<'_, Option<String>> {
        Box::pin(async move {
            let page = self.live_page(thread_id).await?;
            crate::read::read(&page, crate::read::Mode::Text, None, 0)
                .await
                .ok()
        })
    }

    /// On a Mac the tab's window is brought into sight while the person works on it, and put away after.
    fn in_view(&self, thread_id: i64, shown: bool) -> anybot_tools::BoxFuture<'_, ()> {
        Box::pin(async move {
            let Some(page) = self.live_page(thread_id).await else {
                return;
            };
            // elsewhere the windows sit on the browser's own screen, which only the live view shows
            #[cfg(target_os = "macos")]
            if !page.cdp.is_persons() {
                crate::instance::move_window(&page.cdp, &page.tab.target_id, shown).await;
            }
            if shown {
                let _ = page.cmd("Page.bringToFront", json!({})).await;
            }
        })
    }
}
