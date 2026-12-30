//! A browser on the fake screen: windows with tabs, opened by `open_app` and worked by the keys every browser has.

use super::FakeScreen;
use crate::backend::{Act, App, WindowInfo};

/// The program its windows are of.
pub const PROGRAM: &str = "google-chrome";

#[derive(Debug, Clone)]
struct Window {
    id: i64,
    tabs: Vec<String>,
    at: usize,
}

/// The browser of a [`FakeScreen::with_browser`].
#[derive(Debug, Default)]
pub(super) struct FakeBrowser {
    windows: Vec<Window>,
    front: Option<i64>,
    made: i64,
    /// The tabs it brings back when it starts.
    restores: Vec<String>,
    /// Pages that ask before they are left.
    unsaved: Vec<String>,
    /// The desktop closes windows itself, with no key.
    closes: bool,
    asking: bool,
    /// A new window stays behind the one in front.
    behind: bool,
}

impl FakeScreen {
    /// A browser is on this screen, not running yet; it starts with the tabs `restores` the person had.
    #[must_use]
    pub fn with_browser(self, restores: &[&str]) -> Self {
        let restores = restores.iter().map(|t| (*t).to_owned()).collect();
        self.with(|s| {
            s.browser = Some(FakeBrowser {
                restores,
                ..FakeBrowser::default()
            });
        });
        self
    }

    fn browser<T: Default>(&self, f: impl FnOnce(&mut FakeBrowser) -> T) -> T {
        self.with(|s| s.browser.as_mut().map(f).unwrap_or_default())
    }

    /// The person opens a page, in a window of its own or as a tab of the one in front.
    pub fn person_opens(&self, page: &str, new_window: bool) {
        self.browser(|b| {
            // what the person opens comes to the front
            let behind = std::mem::take(&mut b.behind);
            b.open(page, new_window);
            b.behind = behind;
        });
    }

    /// `page` asks before it is left.
    pub fn unsaved(&self, page: &str) {
        self.browser(|b| b.unsaved.push(page.to_owned()));
    }

    /// The desktop can close a window without its keys.
    pub fn closes_windows(&self) {
        self.browser(|b| b.closes = true);
    }

    /// The desktop leaves a new window behind the one in front.
    pub fn opens_behind(&self) {
        self.browser(|b| b.behind = true);
    }

    /// Whether a page is asking if it may be left.
    pub fn asking(&self) -> bool {
        self.browser(|b| b.asking)
    }

    /// The pages of the window in front.
    pub fn front_pages(&self) -> Vec<String> {
        self.browser(|b| {
            let front = b.windows.iter().find(|w| Some(w.id) == b.front);
            front.map(|w| w.tabs.clone()).unwrap_or_default()
        })
    }

    /// The pages open in the browser, window by window.
    pub fn pages(&self) -> Vec<Vec<String>> {
        self.browser(|b| b.windows.iter().map(|w| w.tabs.clone()).collect())
    }
}

impl FakeBrowser {
    fn open(&mut self, page: &str, new_window: bool) {
        let restored = if self.windows.is_empty() {
            self.restores.clone()
        } else {
            Vec::new()
        };
        let front = self.front.or(self.windows.last().map(|w| w.id));
        let into = self.windows.iter_mut().find(|w| Some(w.id) == front);
        match into.filter(|_| !new_window) {
            Some(w) => {
                w.tabs.push(page.to_owned());
                w.at = w.tabs.len() - 1;
                self.front = Some(w.id);
            }
            None => {
                self.made += 1;
                let mut tabs = restored;
                tabs.push(page.to_owned());
                self.windows.push(Window {
                    id: self.made,
                    at: tabs.len() - 1,
                    tabs,
                });
                if !self.behind || self.front.is_none() {
                    self.front = Some(self.made);
                }
            }
        }
    }

    pub(super) fn front(&self) -> Option<App> {
        let w = self.windows.iter().find(|w| Some(w.id) == self.front)?;
        Some(App {
            program: PROGRAM.to_owned(),
            title: w.tabs[w.at].clone(),
        })
    }

    pub(super) fn list(&self) -> Vec<WindowInfo> {
        self.windows
            .iter()
            .map(|w| WindowInfo {
                app: PROGRAM.to_owned(),
                title: w.tabs[w.at].clone(),
                active: Some(w.id) == self.front,
                id: w.id,
                ..WindowInfo::default()
            })
            .collect()
    }

    pub(super) fn raise(&mut self, id: i64) -> bool {
        let there = self.windows.iter().any(|w| w.id == id);
        if there {
            self.front = Some(id);
        }
        there
    }

    /// The desktop is asked to close window `id`.
    pub(super) fn close(&mut self, id: i64) -> bool {
        if self.closes {
            self.close_window(id);
        }
        self.closes
    }

    fn close_window(&mut self, id: i64) {
        let asks = |w: &Window| w.id == id && w.tabs.iter().any(|t| self.unsaved.contains(t));
        if self.windows.iter().any(asks) {
            self.asking = true;
            return;
        }
        self.windows.retain(|w| w.id != id);
        self.front = self.windows.last().map(|w| w.id);
    }

    /// Do `act`; `false` when it is not for the browser.
    pub(super) fn apply(&mut self, act: &Act) -> bool {
        match act {
            Act::OpenApp {
                name,
                file,
                new_window,
                ..
            } if crate::pages::means_browser(name) => {
                self.open(file.as_deref().unwrap_or("New Tab"), *new_window);
                true
            }
            Act::OpenApp { .. } => {
                self.front = None;
                false
            }
            Act::Key { combo } => {
                self.key(combo);
                false
            }
            _ => false,
        }
    }

    fn key(&mut self, combo: &str) {
        let Some(w) = self.windows.iter_mut().find(|w| Some(w.id) == self.front) else {
            return;
        };
        let (id, n) = (w.id, w.tabs.len());
        match combo.replace("cmd", "ctrl").to_lowercase().as_str() {
            "ctrl+tab" => w.at = (w.at + 1) % n,
            "ctrl+shift+tab" => w.at = (w.at + n - 1) % n,
            "ctrl+w" if n > 1 => {
                w.tabs.remove(w.at);
                w.at = w.at.min(n - 2);
            }
            "ctrl+w" | "ctrl+shift+w" => self.close_window(id),
            "escape" => self.asking = false,
            _ => {}
        }
    }
}
