//! What the fake screen has past the one scene it shows: other windows, a long page, a slow program.

use std::time::{Duration, Instant};

use super::{FakeScreen, ScreenDef, State};
use crate::backend::{App, Beyond, Element, Rect, WindowInfo};

/// How far one notch of the wheel moves a long page, in pixels.
pub const NOTCH: i32 = 60;

impl FakeScreen {
    /// The open windows this screen lists.
    pub fn set_windows(&self, windows: Vec<WindowInfo>) {
        self.with(|s| s.windows = windows);
    }

    /// `text` is on the clipboard.
    pub fn set_copied(&self, text: &str) {
        self.with(|s| s.copied = Some(text.to_owned()));
    }

    /// Elements of a long page, each where it is before the wheel turns.
    pub fn set_far(&self, far: Vec<Element>) {
        self.with(|s| s.far = far);
    }

    /// A program that shows what a click does only after `slow`.
    pub fn set_slow(&self, slow: Duration) {
        self.with(|s| s.slow = slow);
    }
}

impl State {
    pub(super) fn whole(&self) -> Rect {
        let side = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
        Rect {
            x: 0,
            y: 0,
            w: side(self.scene.width),
            h: side(self.scene.height),
        }
    }

    /// The program in front: the browser's window, else the one of the scene `screen`.
    pub(super) fn front(&self, screen: &ScreenDef) -> App {
        let browser = self.browser.as_ref().and_then(|b| b.front());
        browser.unwrap_or_else(|| App {
            program: screen.program.clone(),
            title: screen.title.clone(),
        })
    }

    pub(super) fn listed(&self) -> Vec<WindowInfo> {
        let browser = self.browser.as_ref().map(|b| b.list());
        browser.unwrap_or_else(|| self.windows.clone())
    }

    /// What a slow click led to, once its time has come.
    pub(super) fn arrive(&mut self) {
        if let Some((_, to)) = self.coming.take_if(|(at, _)| *at <= Instant::now()) {
            self.now = to;
        }
    }

    pub(super) fn raise(&mut self, window: &WindowInfo) -> bool {
        if let Some(b) = &mut self.browser {
            return b.raise(window.id);
        }
        if !self.windows.iter().any(|w| w.id == window.id) {
            return false;
        }
        let scene = self
            .scene
            .screens
            .iter()
            .find(|(_, s)| s.program == window.app && s.title == window.title)
            .map(|(k, _)| k.clone());
        for w in &mut self.windows {
            w.active = w.id == window.id;
        }
        if let Some(k) = scene {
            self.now = k;
        }
        true
    }

    fn far_now(&self) -> impl Iterator<Item = Element> + '_ {
        self.far.iter().cloned().map(|mut e| {
            e.rect.y -= self.scroll * NOTCH;
            e
        })
    }

    fn sees(&self, e: &Element) -> bool {
        let (x, y) = e.rect.center();
        self.whole().contains(x, y)
    }

    pub(super) fn far_in_sight(&self) -> Vec<Element> {
        self.far_now().filter(|e| self.sees(e)).collect()
    }

    pub(super) fn beyond(&self, want: &str) -> Vec<Beyond> {
        self.far_now()
            .filter(|e| !self.sees(e) && e.name.to_lowercase().contains(want))
            .map(|e| Beyond {
                name: e.name,
                rect: e.rect,
                window: self.whole(),
            })
            .collect()
    }
}
