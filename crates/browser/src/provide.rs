//! A browser for this turn when the machine has none: the one already downloaded, else the
//! person is asked (a question card) whether AnyBot may download Chromium, once; the answer
//! is remembered (`browser.source`).

use std::path::PathBuf;

use anybot_store::{Target, ViewCtx};
use anybot_tools::{ToolContext, ToolOutput};
use serde_json::{Value, json};

use crate::chrome::{self, Pin};
use crate::error::{Error, Result};
use crate::pool::Browser;
use crate::sys::{Driver, Kind};
use crate::words;

/// The setting that remembers what the person chose.
const SOURCE: &str = "browser.source";

/// One way to get a browser, offered on the card. A new way is one more variant here.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Way {
    /// Download the pinned Chromium into the data folder.
    Download(Pin),
    /// The machine's own Safari or Firefox.
    System(Kind),
}

impl Way {
    /// The value remembered in `browser.source`.
    const fn remembered(&self) -> &'static str {
        match self {
            Self::Download(_) => "download",
            Self::System(_) => "system",
        }
    }

    /// The card's choice for this way (the web turns the code into words).
    fn choice(&self) -> String {
        match self {
            Self::Download(pin) => coded("browser_get_download", &json!({ "mb": mb(pin.size) })),
            Self::System(kind) => coded("browser_get_system", &json!({ "name": kind.name() })),
        }
    }
}

/// What a turn gets to open pages with.
pub(crate) enum Got {
    /// A Chromium-family browser to start.
    Exe(PathBuf),
    /// The machine's own Safari or Firefox.
    System(Kind),
}

fn mb(bytes: u64) -> u64 {
    bytes.div_ceil(1_000_000)
}

pub(crate) fn coded(code: &str, params: &Value) -> String {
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
            || (!self.explicit()
                && self.questions().is_some()
                && (self.pin().is_some() || self.system_kind().is_some()))
    }

    /// The ways this machine can get a browser, best first.
    fn ways(&self) -> Vec<Way> {
        let mut ways: Vec<Way> = self.pin().map(Way::Download).into_iter().collect();
        ways.extend(self.system_kind().map(Way::System));
        ways
    }

    /// The browser to start for `ctx`'s call: the one on this machine, the one downloaded
    /// before, the system's own, or (after asking, or as remembered) a fresh download.
    pub(crate) async fn pick(&self, ctx: &ToolContext) -> Result<Got> {
        if let Some(exe) = self.executable() {
            return Ok(Got::Exe(exe));
        }
        let ways = self.ways();
        let (Some(questions), false) = (self.questions(), self.explicit()) else {
            return Err(Error::NoBrowser);
        };
        if ways.is_empty() {
            return Err(Error::NoBrowser);
        }
        let said = self.remembered().await;
        let way = if let Some(w) = ways
            .iter()
            .find(|w| Some(w.remembered()) == said.as_deref())
        {
            w.clone()
        } else {
            let mut choices: Vec<String> = ways.iter().map(Way::choice).collect();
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
                .and_then(|i| ways.get(i).cloned())
            else {
                return Err(Error::Other(words::NO_BROWSER_SKIPPED.to_owned()));
            };
            self.remember(&way).await;
            way
        };
        match way {
            Way::Download(pin) => Ok(Got::Exe(self.download(&pin, ctx).await?)),
            Way::System(kind) => Ok(Got::System(kind)),
        }
    }

    /// The Chromium-family program to start for `ctx`'s call (a system browser is not one).
    pub(crate) async fn ensure_executable(&self, ctx: &ToolContext) -> Result<PathBuf> {
        match self.pick(ctx).await? {
            Got::Exe(exe) => Ok(exe),
            Got::System(_) => Err(Error::NoBrowser),
        }
    }

    /// An action only a Chrome-family browser does, asked for while the system browser is in use:
    /// the person is asked whether to download Chromium now.
    pub(crate) async fn needs_chrome(&self, action: &str, ctx: &ToolContext) -> Result<ToolOutput> {
        let (Some(pin), Some(questions)) = (self.pin(), self.questions()) else {
            return Ok(ToolOutput::error(words::needs_chrome(action, false)));
        };
        let download = Way::Download(pin);
        let choices = vec![download.choice(), skip_choice()];
        let asked = questions
            .ask_card(
                coded("browser_need_chrome", &json!({ "action": action })),
                choices.clone(),
                ctx.clone(),
            )
            .await
            .map_err(Error::Other)?;
        let Way::Download(pin) = &download else {
            return Err(Error::NoBrowser);
        };
        if asked != choices[0] {
            return Ok(ToolOutput::error(words::needs_chrome(action, true)));
        }
        self.remember(&download).await;
        self.system_close().await;
        self.download(pin, ctx).await?;
        Ok(ToolOutput::ok(words::CHROME_READY))
    }

    /// Start the system browser `kind`; Safari that does not allow remote automation yet is
    /// explained on a card, and tried again when the person says it is on.
    pub(crate) async fn system_driver(&self, kind: Kind, ctx: &ToolContext) -> Result<Driver> {
        for _ in 0..3 {
            match self.system_start(kind).await {
                Err(Error::SafariOff) => {
                    let Some(questions) = self.questions() else {
                        return Err(Error::Other(words::SAFARI_OFF.to_owned()));
                    };
                    let retry = coded("browser_safari_retry", &json!({}));
                    let asked = questions
                        .ask_card(
                            coded("browser_safari_ask", &json!({})),
                            vec![retry.clone(), skip_choice()],
                            ctx.clone(),
                        )
                        .await
                        .map_err(Error::Other)?;
                    if asked != retry {
                        return Err(Error::Other(words::SAFARI_SKIPPED.to_owned()));
                    }
                }
                other => return other,
            }
        }
        Err(Error::Other(words::SAFARI_OFF.to_owned()))
    }

    async fn remembered(&self) -> Option<String> {
        let ctx = ViewCtx {
            bot: None,
            device: None,
        };
        let (v, _) = self.inner.db.get_setting(SOURCE, ctx).await.ok()?;
        v.as_str().map(str::to_owned)
    }

    async fn remember(&self, way: &Way) {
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
        self.fetch(pin).await
    }

    /// The size in MB of the Chromium this machine can download, when there is one.
    pub fn chromium_mb(&self) -> Option<u64> {
        self.pin().map(|p| mb(p.size))
    }

    /// Download the pinned Chromium now (管理 › 系統 › 這台電腦, the same download the question
    /// card gives) and remember that choice; the program inside.
    pub async fn install_chromium(&self) -> Result<PathBuf> {
        let pin = self.pin().ok_or(Error::NoBrowser)?;
        self.remember(&Way::Download(pin.clone())).await;
        self.system_close().await;
        self.fetch(&pin).await
    }

    async fn fetch(&self, pin: &Pin) -> Result<PathBuf> {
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
