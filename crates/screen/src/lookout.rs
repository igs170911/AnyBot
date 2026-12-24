//! What the person is pressing or typing into on a screen, for a job they show the Bot. Reading a screen's elements
//! takes a moment, so they are read all along while the person shows; a press then only asks what was there.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anybot_tools::{Field, Spot};
use serde_json::Value;
use tokio::sync::watch;
use tokio::task::AbortHandle;
use tokio::time::Instant;

use crate::backend::{Act, App, Backend, Element, Shot};
use crate::live::input_act;
use crate::redact::mask;

/// The rest between two looks.
const EVERY: Duration = Duration::from_millis(400);
/// How long a press waits for a look at the screen as it is since the last one.
const WAIT: Duration = Duration::from_millis(2500);

/// The screen as it was at `at`.
#[derive(Clone)]
struct Seen {
    at: Instant,
    size: (u32, u32),
    elements: Vec<Element>,
    front: App,
}

/// Looks at one screen until it is dropped.
pub struct Lookout {
    seen: watch::Receiver<Option<Seen>>,
    /// When the person last did something, and the field they last pressed.
    last: Mutex<(Option<Instant>, Option<Element>)>,
    task: AbortHandle,
}

impl std::fmt::Debug for Lookout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Lookout").finish_non_exhaustive()
    }
}

impl Drop for Lookout {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Whether what is typed into an element of `role` may be written down. A terminal is not: it asks for passwords too.
fn field_of(role: &str) -> Field {
    let role = role.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| role.contains(w));
    if has(&["password", "secure"]) {
        Field::Secret
    } else if role == "text"
        || has(&[
            "entry",
            "text field",
            "text area",
            "edit",
            "combo",
            "spin",
            "search",
        ])
    {
        Field::Open
    } else {
        Field::None
    }
}

fn spot_of(e: &Element, front: &App) -> Spot {
    Spot {
        role: e.role.clone(),
        name: e.name.clone(),
        hint: String::new(),
        place: place(front),
        field: field_of(&e.role),
        value: None,
    }
}

fn place(front: &App) -> String {
    format!("{} {}", front.program, front.title)
        .trim()
        .to_owned()
}

impl Lookout {
    /// Start looking at `screen`.
    pub fn new(screen: Arc<dyn Backend>) -> Self {
        let (tx, seen) = watch::channel(None);
        let task = tokio::spawn(async move {
            loop {
                let at = Instant::now();
                if let Ok(mut shot) = screen.shot().await {
                    mask(&mut shot);
                    let Shot {
                        frame,
                        elements,
                        front,
                    } = shot;
                    let size = (frame.w, frame.h);
                    if tx
                        .send(Some(Seen {
                            at,
                            size,
                            elements,
                            front,
                        }))
                        .is_err()
                    {
                        return;
                    }
                }
                tokio::time::sleep(EVERY).await;
            }
        });
        Self {
            seen,
            last: Mutex::default(),
            task: task.abort_handle(),
        }
    }

    fn last(&self) -> std::sync::MutexGuard<'_, (Option<Instant>, Option<Element>)> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The person did something: what was seen before it does not count any more.
    pub fn acted(&self) {
        self.last().0 = Some(Instant::now());
    }

    async fn now(&self) -> Option<Seen> {
        let after = self.last().0;
        let mut seen = self.seen.clone();
        let fresh = seen.wait_for(|s| s.as_ref().is_some_and(|s| after.is_none_or(|t| s.at >= t)));
        let got = tokio::time::timeout(WAIT, fresh).await.ok()?.ok()?;
        got.clone()
    }

    /// What is under the press `input` of the live view.
    pub async fn pressed(&self, input: &Value) -> Spot {
        let Some(seen) = self.now().await else {
            return Spot::unknown();
        };
        let Some(Act::Press { at: (x, y), .. }) = input_act(input, seen.size) else {
            return Spot::unknown();
        };
        let under = seen.elements.iter().filter(|e| e.rect.contains(x, y));
        // the smallest that has a name, else the smallest
        let hit = under
            .min_by_key(|e| (e.name.is_empty(), e.rect.area()))
            .cloned();
        let spot = hit.as_ref().map_or_else(
            || Spot {
                place: place(&seen.front),
                ..Spot::default()
            },
            |e| spot_of(e, &seen.front),
        );
        self.last().1 = hit;
        spot
    }

    /// What the keyboard goes to: the field the desktop says has it, else the one pressed last.
    pub async fn focused(&self) -> Spot {
        let Some(seen) = self.now().await else {
            return Spot::unknown();
        };
        let told = seen
            .elements
            .iter()
            .find(|e| e.states.iter().any(|s| s == "focused") && field_of(&e.role) != Field::None);
        let last = self
            .last()
            .1
            .clone()
            .filter(|e| field_of(&e.role) != Field::None);
        match told.cloned().or(last) {
            Some(e) => spot_of(&e, &seen.front),
            None => Spot {
                place: place(&seen.front),
                ..Spot::unknown()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_support::{DEMO, FakeScreen};

    fn press(x: i32, y: i32) -> Value {
        json!({"type": "down", "x": x, "y": y, "w": 1280, "h": 720})
    }

    #[tokio::test]
    async fn a_press_says_what_it_is_on_and_typing_which_field_it_goes_to() {
        let look = Lookout::new(Arc::new(FakeScreen::new(DEMO)));
        let one = look.pressed(&press(50, 100)).await;
        assert_eq!((one.role.as_str(), one.name.as_str()), ("button", "1"));
        assert_eq!(one.place, "calc Calculator");
        // no field has the keyboard
        assert_eq!(look.focused().await.field, Field::Unknown);
        look.acted();
        let field = look.pressed(&press(50, 30)).await;
        assert_eq!((field.name.as_str(), field.field), ("Display", Field::Open));
        assert_eq!(look.focused().await.name, "Display");
        let bare = look.pressed(&press(900, 600)).await;
        assert_eq!((bare.name.as_str(), bare.field), ("", Field::None));
    }

    // INV-show-1: a password field, and what cannot be told from one, is not open
    #[test]
    fn only_plain_fields_are_open() {
        for (role, field) in [
            ("password text", Field::Secret),
            ("secure text field", Field::Secret),
            ("terminal", Field::None),
            ("button", Field::None),
            ("entry", Field::Open),
            ("Text Field", Field::Open),
        ] {
            assert_eq!(field_of(role), field, "{role}");
        }
    }
}
