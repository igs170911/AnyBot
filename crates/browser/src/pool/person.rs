//! 「你親自登入」 (#550): the Bot's profile opened in an ordinary Chromium window on the person's own
//! desktop, with no debugging port and nothing automated, so a site that turns away automated browsers
//! (Google's 「此瀏覽器或應用程式可能不安全」) sees the person's own browser. One profile is used by one
//! Chromium at a time: the Bot's browser of that profile quits first, its steps wait while the window
//! is open, and when the person closes it the Bot's tabs come back where they were, logged in.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex as StdMutex;
use std::time::Duration;

use anybot_tools::ToolContext;
use tokio::process::{Child, Command};
use tokio::sync::{Notify, oneshot};

use super::{Browser, Entry, Owner};
use crate::error::{Error, Result};
use crate::page::Page;

/// How long a reopened tab is given to load before the Bot goes on.
const LOAD_WAIT: Duration = Duration::from_secs(10);

/// A program to open the person's window with, and the variables that name their desktop.
type Program = (PathBuf, Vec<(String, String)>);

/// A profile open in the person's window: the conversation that opened it, and the Bot's tabs of
/// that profile (who owned each, and its address) to open again when it closes.
struct Held {
    thread: i64,
    tabs: Vec<(Owner, String)>,
}

/// The profiles open in the person's own windows, and who waits for them to close.
#[derive(Default)]
pub(crate) struct Windows {
    open: StdMutex<HashMap<i64, Held>>,
    closed: Notify,
    /// Instead of the browser on the desktop (tests): this program, with these variables.
    program: StdMutex<Option<Program>>,
}

impl Windows {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<i64, Held>> {
        self.open
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// The switches of the person's window: the Bot's profile, stored the way the Bot's browser stores it
/// (so the Bot can read the logins), the page, and nothing else: no debugging port, no automation.
pub(crate) fn person_switches(profile: &Path, url: &str) -> Vec<String> {
    let mut v = vec![
        format!("--user-data-dir={}", profile.display()),
        "--password-store=basic".to_owned(),
        "--use-mock-keychain".to_owned(),
        "--no-first-run".to_owned(),
        "--no-default-browser-check".to_owned(),
    ];
    if !url.is_empty() {
        v.push(url.to_owned());
    }
    v
}

impl Browser {
    /// Open the person's window with this program and these variables instead of the browser on the
    /// desktop (tests).
    #[must_use]
    pub fn with_person_window(self, program: PathBuf, env: Vec<(String, String)>) -> Self {
        if let Ok(mut p) = self.inner.person.program.lock() {
            *p = Some((program, env));
        }
        self
    }

    /// The program and variables of the person's window; `None` without a desktop or a browser.
    fn person_program(&self) -> Option<Program> {
        let set = self
            .inner
            .person
            .program
            .lock()
            .ok()
            .and_then(|p| p.clone());
        set.or_else(|| Some((self.executable()?, crate::desktop::env()?)))
    }

    /// Whether the person can open the Bot's pages in their own window here: this computer has a
    /// desktop and a browser.
    pub fn can_open_for_person(&self) -> bool {
        self.person_program().is_some()
    }

    /// Whether the profile of `thread`'s tab is open in the person's own window.
    pub fn person_window(&self, thread: i64) -> bool {
        self.inner
            .person
            .lock()
            .values()
            .any(|h| h.thread == thread)
    }

    /// Wait while profile `id` is open in the person's window; ends at once when the turn is stopped.
    pub(crate) async fn wait_person_window(&self, id: i64, ctx: &ToolContext) {
        let mut ctx = ctx.clone();
        loop {
            let wake = self.inner.person.closed.notified();
            tokio::pin!(wake);
            // register before looking, so a close between the two is not missed
            wake.as_mut().enable();
            if !self.inner.person.lock().contains_key(&id) {
                return;
            }
            tokio::select! {
                () = &mut wake => {}
                () = ctx.cancelled() => return,
            }
        }
    }

    /// The turn of `owner` ended while its profile was in the person's window: its tabs are not opened again.
    pub(crate) fn forget_person_tabs(&self, owner: Owner) {
        for held in self.inner.person.lock().values_mut() {
            held.tabs.retain(|(o, _)| *o != owner);
        }
    }

    /// Open the page of `thread`'s tab in an ordinary window on the person's desktop, with the same
    /// profile; the person drives until they close it. The receiver hears when it is closed and the
    /// Bot's tabs are back.
    pub async fn open_for_person(&self, thread: i64) -> Result<oneshot::Receiver<()>> {
        let page = self.page_of_thread(thread).await.ok_or(Error::NoTab)?;
        let (program, env) = self
            .person_program()
            .ok_or_else(|| Error::Other("no desktop".into()))?;
        let profile = page.state().profile_id();
        let (url, _) = page.url_title().await;
        if self.inner.person.lock().contains_key(&profile) {
            return Err(Error::Other("already open".into()));
        }
        self.set_taken(thread, true);
        let tabs = self.quit_profile(profile).await;
        self.inner
            .person
            .lock()
            .insert(profile, Held { thread, tabs });
        let mut cmd = Command::new(program);
        cmd.args(person_switches(&self.profile_dir(profile), &url))
            .envs(env)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            // the window is the person's: it stays when this program stops
            .process_group(0);
        let child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                self.person_closed(profile).await;
                return Err(Error::Launch(e.to_string()));
            }
        };
        let (tx, rx) = oneshot::channel();
        let this = self.clone();
        tokio::spawn(async move {
            let mut child: Child = child;
            let _ = child.wait().await;
            this.person_closed(profile).await;
            let _ = tx.send(());
        });
        Ok(rx)
    }

    /// Quit the Bot's browser of `profile`; its tabs, to open again later.
    async fn quit_profile(&self, profile: i64) -> Vec<(Owner, String)> {
        let run = self.inner.running.lock().await.remove(&profile);
        let Some(run) = run else {
            return Vec::new();
        };
        let mut tabs = Vec::new();
        for e in &run.tabs {
            let (url, _) = e.page.url_title().await;
            tabs.push((e.owner, url));
        }
        run.inst.shutdown().await;
        tabs
    }

    /// The person closed the window of `profile`: the Bot's tabs open again (logged in), its steps go on.
    async fn person_closed(&self, profile: i64) {
        let held = self.inner.person.lock().remove(&profile);
        let Some(held) = held else { return };
        if !held.tabs.is_empty() {
            let _ = self.reopen(profile, &held.tabs).await;
        }
        self.inner.person.closed.notify_waiters();
        self.set_taken(held.thread, false);
    }

    /// Start the browser of `profile` again with these tabs, each at its address.
    async fn reopen(&self, profile: i64, tabs: &[(Owner, String)]) -> Result<()> {
        let mut opened: Vec<(Page, &str)> = Vec::new();
        {
            let mut all = self.inner.running.lock().await;
            if let std::collections::hash_map::Entry::Vacant(slot) = all.entry(profile) {
                slot.insert(self.start(profile).await?);
            }
            let Some(run) = all.get_mut(&profile) else {
                return Err(Error::Closed);
            };
            for (owner, url) in tabs {
                let tab = run.inst.open_tab().await?;
                let page = Page::attach(run.inst.cdp().clone(), tab, self.gate()).await?;
                page.state().set_profile(profile);
                run.tabs.push(Entry {
                    page: page.clone(),
                    owner: *owner,
                    last_used: std::time::Instant::now(),
                });
                opened.push((page, url));
            }
        }
        // the addresses were the Bot's own a moment ago: they are opened again without asking
        for (page, url) in opened {
            if url.starts_with("http") {
                let _ = page.navigate(url, LOAD_WAIT).await;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // #550: the person's window is an ordinary browser: nothing automated, nothing hidden
    #[test]
    fn the_persons_window_has_no_debugging_port_and_nothing_automated() {
        let v = person_switches(Path::new("/p/7"), "https://accounts.example/");
        assert!(v.contains(&"--user-data-dir=/p/7".to_owned()));
        assert!(v.contains(&"--password-store=basic".to_owned()));
        assert_eq!(
            v.last().map(String::as_str),
            Some("https://accounts.example/")
        );
        let all = v.join(" ");
        for no in [
            "remote-debugging",
            "automation",
            "AutomationControlled",
            "headless",
            "ozone",
            "user-agent",
        ] {
            assert!(!all.contains(no), "{all}");
        }
        assert!(
            !person_switches(Path::new("/p"), "")
                .iter()
                .any(|s| s.is_empty())
        );
    }
}
