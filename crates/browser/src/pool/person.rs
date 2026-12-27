//! The person's own Chrome, driven over DevTools: their logins are there, and a page is read whole instead of from what
//! the screen shows of it. They let it be done themselves, in Chrome (`chrome://inspect/#remote-debugging`, Chrome 144
//! and later), and Chrome asks them again for each connection; nothing here turns that on or answers for them. Only
//! windows opened for the Bot are touched (INV-br-5).

use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

use anybot_store::BrowserProfile;
use anybot_tools::ToolContext;
use serde_json::json;

use super::{Browser, Running};
use crate::error::{Error, Result};
use crate::instance::Instance;
use crate::launch::parse_port_file;
use crate::page::Page;
use crate::provide::coded;
use crate::words;

/// The person's browser among the running ones: no profile has this id.
pub(super) const PERSON: i64 = 0;
/// How long the person has to press 「Allow」 in Chrome.
const ALLOW_WAIT: Duration = Duration::from_secs(60);
/// How long this computer's own port is tried: it answers or refuses at once.
const PORT_WAIT: Duration = Duration::from_millis(100);

/// Where the browsers of this family keep the profile they start with.
fn usual_dirs(home: &Path) -> Vec<PathBuf> {
    let (root, names): (&str, &[&str]) = if cfg!(target_os = "macos") {
        (
            "Library/Application Support",
            &[
                "Google/Chrome",
                "Chromium",
                "Microsoft Edge",
                "BraveSoftware/Brave-Browser",
            ],
        )
    } else if cfg!(windows) {
        (
            "AppData/Local",
            &[
                "Google/Chrome/User Data",
                "Chromium/User Data",
                "Microsoft/Edge/User Data",
                "BraveSoftware/Brave-Browser/User Data",
            ],
        )
    } else {
        (
            ".config",
            &[
                "google-chrome",
                "chromium",
                "microsoft-edge",
                "BraveSoftware/Brave-Browser",
            ],
        )
    };
    names.iter().map(|n| home.join(root).join(n)).collect()
}

/// The DevTools address of the browser on the profile folder `dir`, when it runs and takes connections.
fn listening(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("DevToolsActivePort")).ok()?;
    let port: u16 = text.lines().next()?.trim().parse().ok()?;
    // the file stays when the browser is killed
    let at = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    TcpStream::connect_timeout(&at, PORT_WAIT).ok()?;
    parse_port_file(&text)
}

impl Browser {
    /// Look for the person's browser in these profile folders instead of the usual places (tests).
    #[must_use]
    pub fn with_person_dirs(self, dirs: Vec<PathBuf>) -> Self {
        if let Ok(mut d) = self.inner.person_dirs.lock() {
            *d = Some(dirs);
        }
        self
    }

    fn person_ws(&self) -> Option<String> {
        let set = self.inner.person_dirs.lock().ok().and_then(|d| d.clone());
        let dirs = set
            .or_else(|| std::env::home_dir().map(|h| usual_dirs(&h)))
            .unwrap_or_default();
        dirs.iter().find_map(|d| listening(d))
    }

    /// Whether the Bot drives the person's own Chrome: `None` when there is no desktop here (it has a browser of its
    /// own then), else whether they let it.
    pub fn person_chrome(&self) -> Option<bool> {
        self.desktop_first().then(|| self.person_ws().is_some())
    }

    /// A new tab for the Bot's own work: in the person's Chrome where they have a desktop and let it, unless a login
    /// profile was asked for by name; else in the browser started for the Bot.
    pub(crate) async fn work_page(
        &self,
        ctx: &ToolContext,
        profile: &BrowserProfile,
        named: bool,
    ) -> Result<Page> {
        if named || !self.inner.desktop_first.load(Ordering::Relaxed) {
            return self.new_page(ctx, profile).await;
        }
        self.watch_turns();
        self.join_person(ctx).await?;
        let mut all = self.inner.running.lock().await;
        self.tab_in(&mut all, PERSON, ctx, profile).await
    }

    async fn joined(&self) -> bool {
        let mut all = self.inner.running.lock().await;
        let alive = all.get_mut(&PERSON).is_some_and(|r| r.inst.alive());
        if !alive {
            all.remove(&PERSON);
        }
        alive
    }

    /// Be connected to the person's Chrome. The connection is kept after the turn: Chrome asks for every new one.
    async fn join_person(&self, ctx: &ToolContext) -> Result<()> {
        let _one = self.inner.joining.lock().await;
        if self.joined().await {
            return Ok(());
        }
        let off = || Error::Other(words::PERSON_CHROME_OFF.to_owned());
        let ws = self.person_ws().ok_or_else(off)?;
        let note = coded("browser_allow", &json!({}));
        // the person sees what is waited for, in the line over the message box
        ctx.progress(&note).await;
        let mut stop = ctx.stop.clone();
        let inst = tokio::select! {
            got = tokio::time::timeout(ALLOW_WAIT, Instance::join(&ws)) => got
                .ok()
                .and_then(std::result::Result::ok)
                .ok_or_else(|| Error::Other(words::PERSON_CHROME_REFUSED.to_owned()))?,
            _ = stop.wait_for(|v| *v) => return Err(Error::Other(words::WAIT_STOPPED.to_owned())),
        };
        let cdp = inst.cdp().clone();
        self.inner.running.lock().await.insert(
            PERSON,
            Running {
                inst,
                tabs: Vec::new(),
            },
        );
        self.watch_popups(PERSON, cdp, None);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_is_there_only_while_its_port_answers() {
        let dir = anybot_store::scratch::path("browser-tests", "person-port");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(listening(&dir), None);
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let n = port.local_addr().unwrap().port();
        std::fs::write(
            dir.join("DevToolsActivePort"),
            format!("{n}\n/devtools/browser/x"),
        )
        .unwrap();
        let want = format!("ws://127.0.0.1:{n}/devtools/browser/x");
        assert_eq!(listening(&dir), Some(want));
        drop(port);
        assert_eq!(listening(&dir), None);
    }

    #[test]
    fn chrome_is_looked_for_first_in_the_persons_home() {
        let dirs = usual_dirs(Path::new("/home/me"));
        assert_eq!(dirs.len(), 4);
        assert!(dirs.iter().all(|d| d.starts_with("/home/me")));
        assert!(dirs[0].to_string_lossy().to_lowercase().contains("google"));
    }
}
