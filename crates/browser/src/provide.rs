//! A browser for this turn when the machine has none: the one already downloaded, else the
//! person is asked (a question card) whether AnyBot may download Chromium, once; the answer
//! is remembered (`browser.source`).

use std::path::PathBuf;

use anybot_store::{Target, ViewCtx};
use anybot_tools::ToolContext;
use serde_json::{Value, json};

use crate::chrome::{self, Pin};
use crate::error::{Error, Result};
use crate::pool::Browser;
use crate::words;

/// The setting that remembers what the person chose.
const SOURCE: &str = "browser.source";

/// One way to get a browser, offered on the card. A new way is one more variant here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// Download the pinned Chromium into the data folder.
    Download,
}

impl Way {
    /// The value remembered in `browser.source`.
    const fn remembered(self) -> &'static str {
        match self {
            Self::Download => "download",
        }
    }

    /// The card's choice for this way (the web turns the code into words).
    fn choice(self, pin: &Pin) -> String {
        match self {
            Self::Download => coded("browser_get_download", &json!({ "mb": mb(pin.size) })),
        }
    }
}

fn mb(bytes: u64) -> u64 {
    bytes.div_ceil(1_000_000)
}

fn coded(code: &str, params: &Value) -> String {
    format!("@i18n:{}", json!({ "code": code, "params": params }))
}

/// The card's choice that gets nothing.
fn skip_choice() -> String {
    coded("browser_get_skip", &json!({}))
}

impl Browser {
    /// The folder downloaded browsers live in.
    pub(crate) fn browsers_dir(&self) -> PathBuf {
        anybot_tools::paths::data_dir(&self.inner.db).join("browsers")
    }

    /// The download this machine can take, when there is one.
    pub(crate) fn pin(&self) -> Option<Pin> {
        let at = self.inner.pin.lock().ok().and_then(|p| p.clone());
        at.or_else(|| chrome::pin_for(std::env::consts::OS, std::env::consts::ARCH))
    }

    /// Download from this address instead of the pinned one (tests).
    #[must_use]
    pub fn with_pin(self, pin: Pin) -> Self {
        if let Ok(mut p) = self.inner.pin.lock() {
            *p = Some(pin);
        }
        self
    }

    /// Whether a turn could get a browser: one is here, or the person can be asked for one.
    pub(crate) fn could_get(&self) -> bool {
        self.executable().is_some()
            || (!self.explicit() && self.questions().is_some() && self.pin().is_some())
    }

    /// The browser to start for `ctx`'s call: the one on this machine, the one downloaded
    /// before, or (after asking, or as remembered) a fresh download.
    pub(crate) async fn ensure_executable(&self, ctx: &ToolContext) -> Result<PathBuf> {
        if let Some(exe) = self.executable() {
            return Ok(exe);
        }
        let (Some(pin), Some(questions), false) = (self.pin(), self.questions(), self.explicit())
        else {
            return Err(Error::NoBrowser);
        };
        let ways = [Way::Download];
        let way = if self.remembered().await.as_deref() == Some(Way::Download.remembered()) {
            Way::Download
        } else {
            let mut choices: Vec<String> = ways.iter().map(|w| w.choice(&pin)).collect();
            choices.push(skip_choice());
            let asked = questions
                .ask_card(
                    coded("browser_get_ask", &json!({})),
                    choices.clone(),
                    ctx.clone(),
                )
                .await
                .map_err(Error::Other)?;
            let Some(way) = choices
                .iter()
                .position(|c| *c == asked)
                .and_then(|i| ways.get(i).copied())
            else {
                return Err(Error::Other(words::NO_BROWSER_SKIPPED.to_owned()));
            };
            self.remember(way).await;
            way
        };
        match way {
            Way::Download => self.download(&pin, ctx).await,
        }
    }

    async fn remembered(&self) -> Option<String> {
        let ctx = ViewCtx {
            bot: None,
            device: None,
        };
        let (v, _) = self.inner.db.get_setting(SOURCE, ctx).await.ok()?;
        v.as_str().map(str::to_owned)
    }

    async fn remember(&self, way: Way) {
        // not being able to remember only means the person is asked again next time
        let _ = self
            .inner
            .db
            .set_setting(SOURCE, Target::System, json!(way.remembered()), "browser")
            .await;
    }

    /// Download and unpack the pinned Chromium; the program inside.
    async fn download(&self, pin: &Pin, ctx: &ToolContext) -> Result<PathBuf> {
        let note = coded(
            "browser_downloading",
            &json!({ "version": pin.version, "mb": mb(pin.size) }),
        );
        // the person sees why this step takes a while; failing to show it changes nothing
        let _ = ctx.emit("turn.note", &json!({ "text": note })).await;
        let dir = self.browsers_dir();
        let fail = |why: &dyn std::fmt::Display| Error::Other(words::browser_download_failed(why));
        let name = format!("chrome-{}-{}.zip", pin.version, pin.plat);
        let zip = anybot_update::fetch_pinned(&pin.url, pin.sha256, pin.size, &dir, &name)
            .await
            .map_err(|e| fail(&e))?;
        let to = dir.join(format!("{}-{}", pin.version, pin.plat));
        let part = dir.join(format!("{}-{}.tmp", pin.version, pin.plat));
        let (zip2, part2) = (zip.clone(), part.clone());
        let done = tokio::task::spawn_blocking(move || chrome::unpack(&zip2, &part2)).await;
        let _ = tokio::fs::remove_file(&zip).await;
        done.map_err(|e| fail(&e))?.map_err(|e| fail(&e))?;
        let _ = tokio::fs::remove_dir_all(&to).await;
        tokio::fs::rename(&part, &to).await.map_err(|e| fail(&e))?;
        chrome::downloaded(&dir).ok_or_else(|| fail(&"no program in the download"))
    }
}

#[cfg(test)]
#[path = "provide_tests.rs"]
mod tests;
