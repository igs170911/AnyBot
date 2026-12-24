//! The machine's own browser as the fallback (#665): Firefox over WebDriver BiDi, Safari over
//! `safaridriver`. One backend interface ([`Driver`]) with the two protocols behind it; the
//! actions it supports are in `sys/actions.rs`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anybot_tools::needs::{Probe, find_firefox, find_safaridriver};
use tokio::process::{Child, Command};

use crate::error::{Error, Result};
use crate::pool::Browser;

mod actions;
mod bidi;
mod classic;
#[cfg(test)]
mod odd_tests;
// two attributes, not cfg(all(test, …)): clippy only takes a plain cfg(test) for test code
#[cfg(test)]
#[cfg(target_os = "macos")]
mod real_tests;
#[cfg(test)]
mod tests;

pub(crate) use actions::run;

/// How long a started browser or driver has to answer.
const START_WAIT: Duration = Duration::from_secs(25);

/// Which system browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Firefox, over WebDriver BiDi (`--remote-debugging-port`).
    Firefox,
    /// Safari, over `safaridriver` (a Mac only).
    Safari,
}

impl Kind {
    /// The name the card shows.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Firefox => "Firefox",
            Self::Safari => "Safari",
        }
    }
}

impl Kind {
    /// Its program (Firefox itself, Safari's driver), if this machine has it.
    pub(crate) fn program(self) -> Option<PathBuf> {
        let probe = Probe::here(false);
        match self {
            Self::Firefox => find_firefox(&probe),
            Self::Safari => find_safaridriver(&probe).filter(|_| cfg!(target_os = "macos")),
        }
    }
}

/// The system browser this machine has: Firefox first (needs nothing from the person), then Safari.
pub(crate) fn available() -> Option<(Kind, PathBuf)> {
    [Kind::Firefox, Kind::Safari]
        .into_iter()
        .find_map(|k| k.program().map(|p| (k, p)))
}

/// One system browser, started or reached: what an action talks to.
pub(crate) enum Driver {
    /// Firefox.
    Bidi(bidi::Bidi),
    /// Safari.
    Classic(classic::Classic),
}

impl Driver {
    /// Go to `url` and wait for the page to load.
    pub(crate) async fn navigate(&self, url: &str) -> Result<()> {
        match self {
            Self::Bidi(b) => b.navigate(url).await,
            Self::Classic(c) => c.navigate(url).await,
        }
    }

    /// Run the JavaScript expression `expr` (it gives a string) in the page.
    pub(crate) async fn eval(&self, expr: &str) -> Result<String> {
        match self {
            Self::Bidi(b) => b.eval(expr).await,
            Self::Classic(c) => c.eval(expr).await,
        }
    }

    /// The page as a PNG.
    pub(crate) async fn screenshot(&self) -> Result<Vec<u8>> {
        match self {
            Self::Bidi(b) => b.screenshot().await,
            Self::Classic(c) => c.screenshot().await,
        }
    }

    /// One step back in the history.
    pub(crate) async fn back(&self) -> Result<()> {
        match self {
            Self::Bidi(b) => b.back().await,
            Self::Classic(c) => c.back().await,
        }
    }

    /// Quit the browser (its profile folder stays).
    pub(crate) async fn shutdown(self) {
        match self {
            Self::Bidi(b) => b.shutdown().await,
            Self::Classic(c) => c.shutdown().await,
        }
    }
}

/// A free port on this machine for a browser or driver to listen on.
pub(super) async fn free_port() -> Result<u16> {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| Error::Launch(e.to_string()))?;
    Ok(l.local_addr()
        .map_err(|e| Error::Launch(e.to_string()))?
        .port())
}

/// Start `exe` with `args`, on its own process group, with no desktop of its own to open on.
pub(super) fn spawn(exe: &Path, args: &[String]) -> Result<Child> {
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    anybot_tools::group::own(&mut cmd)
        .spawn()
        .map_err(|e| Error::Launch(e.to_string()))
}

/// Quit `child` and kill it if it will not.
pub(super) async fn end(mut child: Child) {
    if tokio::time::timeout(Duration::from_secs(3), child.wait())
        .await
        .is_err()
    {
        let _ = child.kill().await;
    }
}

impl Browser {
    /// The system browser a turn could use, if there is one (tests give one with an address).
    pub(crate) fn system_kind(&self) -> Option<Kind> {
        let test = self.inner.sys_test.lock().ok().and_then(|t| t.clone());
        match test {
            Some((kind, _)) => Some(kind),
            None => available().map(|(k, _)| k),
        }
    }

    /// Use a browser already listening at `url` (a `ws://` BiDi endpoint, or the `http://`
    /// address of a WebDriver) instead of starting one (tests).
    #[must_use]
    pub fn with_system_endpoint(self, safari: bool, url: &str) -> Self {
        let kind = if safari { Kind::Safari } else { Kind::Firefox };
        if let Ok(mut t) = self.inner.sys_test.lock() {
            *t = Some((kind, url.to_owned()));
        }
        self
    }

    /// Use the machine's own `kind` even where another is found first (the real tests).
    #[must_use]
    pub fn with_system_kind(self, safari: bool) -> Self {
        self.with_system_endpoint(safari, "")
    }

    /// Whether a system browser is open right now.
    pub(crate) async fn system_open(&self) -> bool {
        self.inner.sys.lock().await.is_some()
    }

    /// The profile folder of the system browser `kind`, apart from Chromium's.
    pub(crate) fn system_dir(&self, kind: Kind) -> PathBuf {
        self.browsers_dir().join(match kind {
            Kind::Firefox => "firefox-profile",
            Kind::Safari => "safari",
        })
    }

    /// Start the system browser `kind` (or reach the test one).
    pub(crate) async fn system_start(&self, kind: Kind) -> Result<Driver> {
        let test = self.inner.sys_test.lock().ok().and_then(|t| t.clone());
        if let Some((_, url)) = test.filter(|(_, url)| !url.is_empty()) {
            return match kind {
                Kind::Firefox => Ok(Driver::Bidi(bidi::Bidi::connect(&url, None).await?)),
                Kind::Safari => Ok(Driver::Classic(classic::Classic::open(&url, None).await?)),
            };
        }
        let exe = kind.program().ok_or(Error::NoBrowser)?;
        match kind {
            Kind::Firefox => Ok(Driver::Bidi(
                bidi::Bidi::start(&exe, &self.system_dir(kind)).await?,
            )),
            Kind::Safari => Ok(Driver::Classic(classic::Classic::start(&exe).await?)),
        }
    }

    /// Quit the system browser, if one is open.
    pub(crate) async fn system_close(&self) {
        let open = self.inner.sys.lock().await.take();
        if let Some(driver) = open {
            driver.shutdown().await;
        }
    }
}
