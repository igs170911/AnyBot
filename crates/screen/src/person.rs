//! The person's hand on a screen in the live view (FR-scr-15): what it holds down stays down while the page says so,
//! and nothing stays down when the page goes quiet (INV-live-9).

use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use tokio::sync::Mutex;
use tokio::time::Instant;

use crate::backend::{Act, Backend, Error, Result};
use crate::input::Button;
use crate::live::{input_act, names};

/// A key is let go when the page has not been heard for this long: shorter than the time a desktop waits before it
/// repeats a key (0.5 s or more), so a slow line never makes one press into many.
const KEY_WITHIN: Duration = Duration::from_millis(250);
/// The same for buttons and modifier keys, which repeat nothing: a short pause of the line does not end a drag.
const REST_WITHIN: Duration = Duration::from_millis(1500);

/// One person's hand (one page): give it what the page tells, in order.
#[derive(Default)]
pub struct Person {
    hand: Arc<Mutex<Hand>>,
}

#[derive(Default)]
struct Hand {
    screen: Option<Arc<dyn Backend>>,
    /// The keys held, each by its place on the person's keyboard (`KeyA`) and its name.
    keys: Vec<(String, String)>,
    mods: Vec<String>,
    buttons: Vec<Button>,
    /// Where the pointer was last.
    at: (i32, i32),
    heard: Option<Instant>,
    watched: bool,
}

impl Person {
    /// Do what the page told (`input`) on `screen`.
    pub async fn input(&self, screen: &Arc<dyn Backend>, input: &Value) -> Result<()> {
        let mut hand = self.hand.lock().await;
        let same = hand.screen.as_ref().is_some_and(|s| Arc::ptr_eq(s, screen));
        if !same {
            hand.let_go().await;
            hand.screen = Some(screen.clone());
        }
        let done = hand.take(screen, input).await;
        hand.heard = Some(Instant::now());
        if hand.holds_any() && !hand.watched {
            hand.watched = true;
            tokio::spawn(watch(self.hand.clone()));
        }
        done
    }
}

/// Let go of what the page no longer says is held, until nothing is.
async fn watch(hand: Arc<Mutex<Hand>>) {
    loop {
        let rest = {
            let mut hand = hand.lock().await;
            let quiet = hand.heard.map_or(REST_WITHIN, |t| t.elapsed());
            if quiet >= REST_WITHIN {
                hand.let_go().await;
            } else if quiet >= KEY_WITHIN {
                hand.keep_keys(&[]).await;
            }
            if !hand.holds_any() {
                hand.watched = false;
                return;
            }
            let until = if hand.keys.is_empty() {
                REST_WITHIN
            } else {
                KEY_WITHIN
            };
            until.saturating_sub(quiet)
        };
        tokio::time::sleep(rest).await;
    }
}

fn hold(key: &str, down: bool) -> Act {
    Act::Hold {
        key: key.to_owned(),
        down,
    }
}

impl Hand {
    fn holds_any(&self) -> bool {
        !(self.keys.is_empty() && self.mods.is_empty() && self.buttons.is_empty())
    }

    /// Something comes up. A desktop that went away has nothing down any more, so its failure is nobody's.
    async fn up(&self, act: Act) {
        if let Some(screen) = &self.screen {
            let _ = screen.act_by_person(act).await;
        }
    }

    async fn let_go(&mut self) {
        self.keep_keys(&[]).await;
        self.keep_buttons(0).await;
        self.keep_mods(&[]).await;
    }

    async fn keep_keys(&mut self, codes: &[String]) {
        let (kept, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.keys)
            .into_iter()
            .partition(|(code, _)| codes.contains(code));
        self.keys = kept;
        for (_, key) in gone {
            self.up(hold(&key, false)).await;
        }
    }

    async fn keep_mods(&mut self, mods: &[String]) {
        let (kept, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.mods)
            .into_iter()
            .partition(|m| mods.contains(m));
        self.mods = kept;
        for m in gone.into_iter().rev() {
            self.up(hold(&m, false)).await;
        }
    }

    /// Let go of the buttons not in `bits` (1 left, 2 right, 4 middle, as a browser counts them).
    async fn keep_buttons(&mut self, bits: u64) {
        let bit = |b: &Button| match b {
            Button::Left => 1,
            Button::Right => 2,
            Button::Middle => 4,
        };
        let (kept, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.buttons)
            .into_iter()
            .partition(|b| bits & bit(b) != 0);
        self.buttons = kept;
        for button in gone {
            self.up(Act::Press {
                at: self.at,
                button,
                down: false,
                mods: Vec::new(),
            })
            .await;
        }
    }

    /// Hold exactly the modifier keys `mods`; the ones this desktop cannot hold are given back, to go with the action.
    async fn hold_mods(
        &mut self,
        screen: &Arc<dyn Backend>,
        mods: Vec<String>,
    ) -> Result<Vec<String>> {
        self.keep_mods(&mods).await;
        let mut rest = Vec::new();
        for m in mods {
            if self.mods.contains(&m) {
                continue;
            }
            if screen.holds(&m) {
                screen.act_by_person(hold(&m, true)).await?;
                self.mods.push(m);
            } else {
                rest.push(m);
            }
        }
        Ok(rest)
    }

    async fn take(&mut self, screen: &Arc<dyn Backend>, input: &Value) -> Result<()> {
        let kind = input["type"].as_str().unwrap_or_default();
        if kind == "held" {
            self.keep_keys(&names(input, "codes")).await;
            self.keep_buttons(input["buttons"].as_u64().unwrap_or(0))
                .await;
            self.keep_mods(&names(input, "mods")).await;
            return Ok(());
        }
        if kind == "key" && self.hold_key(screen, input).await? {
            return Ok(());
        }
        let size = match screen.live_size().await {
            Some(size) => size,
            None => {
                let f = screen.live().await?;
                (f.w, f.h)
            }
        };
        let act = input_act(input, size).ok_or_else(|| Error::Failed("not an input".to_owned()))?;
        let act = self.with_mods(screen, act).await?;
        let (at, pressed) = match &act {
            Act::Move { at } | Act::Wheel { at, .. } => (Some(*at), None),
            Act::Press {
                at, button, down, ..
            } => (Some(*at), Some((*button, *down))),
            _ => (None, None),
        };
        self.at = at.unwrap_or(self.at);
        // told before it is done: a press that failed half way is let go of too
        if let Some((button, down)) = pressed {
            self.buttons.retain(|b| *b != button);
            if down {
                self.buttons.push(button);
            }
        }
        screen.act_by_person(act).await
    }

    /// `act` with its modifier keys held, or still in it where they cannot be. What is typed is typed with none.
    async fn with_mods(&mut self, screen: &Arc<dyn Backend>, act: Act) -> Result<Act> {
        Ok(match act {
            Act::Press {
                at,
                button,
                down,
                mods,
            } => Act::Press {
                at,
                button,
                down,
                mods: self.hold_mods(screen, mods).await?,
            },
            Act::Wheel { at, turn, mods } => Act::Wheel {
                at,
                turn,
                mods: self.hold_mods(screen, mods).await?,
            },
            Act::Type { .. } | Act::Key { .. } | Act::NextInputMethod => {
                self.keep_mods(&[]).await;
                act
            }
            _ => act,
        })
    }

    /// Hold the key `input` tells, when it has a place on the keyboard (`code`), makes no character and can be held
    /// here; `false`: it is to be pressed and let go at once.
    async fn hold_key(&mut self, screen: &Arc<dyn Backend>, input: &Value) -> Result<bool> {
        let (Some(code), Some(key)) = (input["code"].as_str(), input["key"].as_str()) else {
            return Ok(false);
        };
        if key.chars().count() < 2 || !screen.holds(key) {
            return Ok(false);
        }
        let mods = names(input, "mods");
        if mods.iter().any(|m| !screen.holds(m)) {
            return Ok(false);
        }
        self.hold_mods(screen, mods).await?;
        // the page tells a held key again and again: the desktop repeats it by itself
        if !self.keys.iter().any(|(c, _)| c == code) {
            screen.act_by_person(hold(key, true)).await?;
            self.keys.push((code.to_owned(), key.to_owned()));
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests;
