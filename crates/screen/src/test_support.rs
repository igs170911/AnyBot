//! A fake screen for the tests (NFR-scr-6): a scene written as JSON, and
//! actions that change what the next look shows, so the whole flow of the
//! tool can run without a desktop. Never in a build of the program.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use anybot_tools::BoxFuture;
use serde::Deserialize;

use crate::backend::{Act, App, Backend, Element, Error, NotReady, Rect, Result, Shot, Status};
use crate::frame::Frame;
use crate::user::Activity;

/// A scene with a calculator, a files window, a shop, a card page, a page asking for a picture code and a window of
/// AnyBot itself.
pub const DEMO: &str = r#"{
  "width": 1280, "height": 720, "start": "calc",
  "screens": {
    "calc": { "program": "calc", "title": "Calculator", "elements": [
      {"key":"disp","role":"text field","name":"Display","rect":[20,20,300,40]},
      {"key":"b1","role":"button","name":"1","rect":[20,80,60,40]},
      {"key":"b2","role":"button","name":"2","rect":[90,80,60,40]},
      {"key":"plus","role":"button","name":"+","rect":[160,80,60,40]},
      {"key":"eq","role":"button","name":"=","rect":[230,80,60,40]},
      {"key":"inert","role":"label","name":"Ready","rect":[20,140,100,20]},
      {"key":"to_files","role":"button","name":"Open files","rect":[20,200,120,40],"goto":"files"}
    ]},
    "files": { "program": "files", "title": "Files", "elements": [
      {"key":"search","role":"text field","name":"Search","rect":[20,20,300,40]},
      {"key":"doc","role":"link","name":"report.txt","rect":[20,80,200,30]},
      {"key":"back","role":"button","name":"Calculator","rect":[20,200,120,40],"goto":"calc"}
    ]},
    "shop": { "program": "shop", "title": "Shop", "elements": [
      {"key":"pay","role":"button","name":"Pay now","rect":[20,20,160,40]},
      {"key":"bin","role":"button","name":"Empty trash","rect":[20,80,160,40]},
      {"key":"fine","role":"button","name":"Details","rect":[20,140,160,40]}
    ]},
    "card": { "program": "wallet", "title": "Wallet", "elements": [
      {"key":"num","role":"label","name":"Card 4111 1111 1111 1111","rect":[20,20,400,30]},
      {"key":"otpw","role":"label","name":"驗證碼","rect":[20,80,100,30]},
      {"key":"otp","role":"label","name":"482913","rect":[130,80,100,30]}
    ]},
    "code": { "program": "signup", "title": "Sign up", "elements": [
      {"key":"head","role":"heading","name":"請輸入驗證碼","rect":[20,20,300,40]},
      {"key":"pic","role":"canvas","name":"","rect":[20,80,220,70]},
      {"key":"answer","role":"text field","name":"驗證碼","rect":[20,170,200,40]},
      {"key":"send","role":"button","name":"送出","rect":[240,170,100,40]}
    ]},
    "anybot": { "program": "browser", "title": "AnyBot - 設定", "elements": [
      {"key":"save","role":"button","name":"Save","rect":[20,20,100,40]}
    ]}
  }
}"#;

#[derive(Deserialize)]
struct Scene {
    width: u32,
    height: u32,
    start: String,
    screens: HashMap<String, ScreenDef>,
}

#[derive(Deserialize)]
struct ScreenDef {
    program: String,
    title: String,
    elements: Vec<ElementDef>,
}

#[derive(Deserialize)]
struct ElementDef {
    key: String,
    role: String,
    name: String,
    rect: [i32; 4],
    #[serde(default)]
    goto: Option<String>,
    /// What the field shows before anything is typed (an address bar).
    #[serde(default)]
    value: String,
}

struct State {
    scene: Scene,
    now: String,
    typed: HashMap<String, String>,
    /// The part of a field's text that is selected (in characters): typing without `replace` takes its place.
    selected: HashMap<String, (usize, usize)>,
    focus: Option<String>,
    /// The element last clicked: it shows as pressed, so clicking another is a visible change and the same again is not.
    clicked: Option<String>,
    scroll: i32,
    acts: Vec<Act>,
    status: Status,
    /// Every look fails with this (the screen went away).
    broken: Option<String>,
    looks: u32,
    /// Typed text never reaches a field (a field the keys do not get into).
    deaf: bool,
    /// Where the pointer is, when this screen can tell.
    cursor: Option<(i32, i32)>,
    /// Elements a look does not reach (the end of a big page's tree), found only by looking for their name.
    deep: Vec<Element>,
    /// The person at this screen, when it is one that is watched (M6-polish.4).
    person: Option<Arc<Activity>>,
    /// The person moves in right after this many actions were sent.
    person_after_acts: Option<usize>,
    /// The person moves in while text is typed, after this many characters.
    person_while_typing: Option<usize>,
}

/// The fake screen. Cloning shares the same screen.
#[derive(Clone)]
pub struct FakeScreen {
    state: Arc<Mutex<State>>,
}

impl FakeScreen {
    /// A screen showing `scene`; stops the test when the scene is not valid.
    pub fn new(scene: &str) -> Self {
        let scene: Scene = match serde_json::from_str(scene) {
            Ok(s) => s,
            Err(e) => unreachable!("the scene is not valid: {e}"),
        };
        let now = scene.start.clone();
        Self {
            state: Arc::new(Mutex::new(State {
                scene,
                now,
                typed: HashMap::new(),
                selected: HashMap::new(),
                focus: None,
                clicked: None,
                scroll: 0,
                acts: Vec::new(),
                status: Status::Ready,
                broken: None,
                looks: 0,
                deaf: false,
                cursor: None,
                deep: Vec::new(),
                person: None,
                person_after_acts: None,
                person_while_typing: None,
            })),
        }
    }

    /// [`DEMO`].
    pub fn demo() -> Self {
        Self::new(DEMO)
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Everything done to the screen so far.
    pub fn acts(&self) -> Vec<Act> {
        self.with(|s| s.acts.clone())
    }

    /// How many times the screen was looked at.
    pub fn looks(&self) -> u32 {
        self.with(|s| s.looks)
    }

    /// What is typed into the element `key`.
    pub fn typed(&self, key: &str) -> String {
        self.with(|s| s.typed.get(key).cloned().unwrap_or_default())
    }

    /// Put `text` in the field `key` with the characters `from..to` of it selected (the file manager selects a name
    /// without its extension).
    pub fn holding(&self, key: &str, text: &str, from: usize, to: usize) {
        self.with(|s| {
            s.typed.insert(key.to_owned(), text.to_owned());
            s.selected.insert(key.to_owned(), (from, to));
        });
    }

    /// Show the scene `name`, as if the user switched windows.
    pub fn show(&self, name: &str) {
        self.with(|s| name.clone_into(&mut s.now));
    }

    /// Change what `status` answers.
    pub fn set_status(&self, status: Status) {
        self.with(|s| s.status = status);
    }

    /// Let typed text reach its field, or not.
    pub fn set_cursor(&self, at: Option<(i32, i32)>) {
        self.with(|s| s.cursor = at);
    }

    /// A screen where the person at the desk is watched: `activity` is told of their input.
    #[must_use]
    pub fn watching(self, activity: Arc<Activity>) -> Self {
        self.with(|s| s.person = Some(activity));
        self
    }

    /// The person uses the mouse right after `n` actions were sent.
    pub fn person_after_acts(&self, n: usize) {
        self.with(|s| s.person_after_acts = Some(n));
    }

    /// The person uses the keyboard while text is typed, after `n` characters.
    pub fn person_while_typing(&self, n: usize) {
        self.with(|s| s.person_while_typing = Some(n));
    }

    /// Elements past what a look reads, found only by [`Backend::find`].
    pub fn set_deep(&self, deep: Vec<Element>) {
        self.with(|s| s.deep = deep);
    }

    pub fn set_deaf(&self, deaf: bool) {
        self.with(|s| s.deaf = deaf);
    }

    /// Make every look fail with `why`; `None` mends it.
    pub fn break_with(&self, why: Option<&str>) {
        self.with(|s| s.broken = why.map(str::to_owned));
    }

    /// Replace a scene's elements' names, for a test that needs a particular text on the screen.
    pub fn rename(&self, key: &str, name: &str) {
        self.with(|s| {
            for screen in s.scene.screens.values_mut() {
                for e in &mut screen.elements {
                    if e.key == key {
                        name.clone_into(&mut e.name);
                    }
                }
            }
        });
    }
}

fn color(text: &str) -> [u8; 4] {
    let h = text
        .bytes()
        .fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    [
        (h & 0x7f) as u8 + 100,
        (h >> 8 & 0x7f) as u8 + 100,
        (h >> 16 & 0x7f) as u8 + 100,
        255,
    ]
}

fn rect(r: [i32; 4]) -> Rect {
    Rect {
        x: r[0],
        y: r[1],
        w: r[2],
        h: r[3],
    }
}

impl State {
    fn screen(&self) -> Result<&ScreenDef> {
        self.scene
            .screens
            .get(&self.now)
            .ok_or_else(|| Error::Failed(format!("no screen {}", self.now)))
    }

    fn shot(&self) -> Result<Shot> {
        let screen = self.screen()?;
        let typed: String = {
            let mut t: Vec<_> = self.typed.iter().collect();
            t.sort();
            format!("{t:?}")
        };
        let mut frame = Frame::new(
            self.scene.width,
            self.scene.height,
            color(&format!(
                "{}{}{typed}{:?}",
                self.now, self.scroll, self.clicked
            )),
        );
        let elements: Vec<Element> = screen
            .elements
            .iter()
            .map(|e| Element {
                key: e.key.clone(),
                role: e.role.clone(),
                name: e.name.clone(),
                value: self
                    .typed
                    .get(&e.key)
                    .cloned()
                    .unwrap_or_else(|| e.value.clone()),
                rect: rect(e.rect),
                app: screen.program.clone(),
                states: Vec::new(),
            })
            .collect();
        for e in &elements {
            frame.fill(e.rect, color(&e.key));
        }
        Ok(Shot {
            frame,
            elements,
            front: App {
                program: screen.program.clone(),
                title: screen.title.clone(),
            },
        })
    }

    fn click(&mut self, at: (i32, i32)) -> Result<()> {
        let hit = self
            .screen()?
            .elements
            .iter()
            .filter(|e| rect(e.rect).contains(at.0, at.1))
            .min_by_key(|e| rect(e.rect).area());
        let Some(hit) = hit else { return Ok(()) };
        let (key, goto, role) = (hit.key.clone(), hit.goto.clone(), hit.role.clone());
        if role == "text field" {
            self.focus = Some(key.clone());
        }
        self.clicked = Some(key);
        if let Some(to) = goto {
            self.now = to;
        }
        Ok(())
    }

    fn apply(&mut self, act: &Act) -> Result<()> {
        match act {
            // a button let go is a click where the pointer is
            Act::Click { at, .. }
            | Act::Press {
                at, down: false, ..
            } => self.click(*at),
            Act::Type { .. } if self.deaf => Ok(()),
            Act::Type {
                text,
                into,
                replace,
            } => {
                if let Some(e) = into {
                    self.focus = Some(e.key.clone());
                }
                let key = self.focus.clone().unwrap_or_else(|| "_".to_owned());
                let sel = self.selected.remove(&key);
                // a person moving in stops the typing where it is, as the real keyboard does
                let (text, stopped) = match (self.person_while_typing, &self.person) {
                    (Some(n), Some(p)) if n < text.chars().count() => {
                        p.touch();
                        let of = text.chars().count();
                        (text.chars().take(n).collect::<String>(), Some((n, of)))
                    }
                    _ => (text.clone(), None),
                };
                let field = self.typed.entry(key).or_default();
                if *replace {
                    field.clear();
                }
                let chars: Vec<char> = field.chars().collect();
                let (from, to) = sel.map_or((chars.len(), chars.len()), |(a, b)| {
                    (a.min(chars.len()), b.clamp(a.min(chars.len()), chars.len()))
                });
                let (head, tail): (String, String) =
                    (chars[..from].iter().collect(), chars[to..].iter().collect());
                *field = format!("{head}{text}{tail}");
                match stopped {
                    Some((done, of)) => Err(Error::NotReady(NotReady::with(
                        "user_took_over",
                        serde_json::json!({"done": done, "of": of}),
                    ))),
                    None => Ok(()),
                }
            }
            Act::Scroll { lines, .. } | Act::ScrollHorizontal { lines, .. } => {
                // a page has an end and a top: past them the wheel shows nothing
                self.scroll = (self.scroll + lines).clamp(0, 9);
                Ok(())
            }
            Act::OpenApp { name, .. } => {
                let found = self
                    .scene
                    .screens
                    .iter()
                    .find(|(k, s)| *k == name || s.program == *name)
                    .map(|(k, _)| k.clone());
                match found {
                    Some(k) => {
                        self.now = k;
                        Ok(())
                    }
                    None => Err(Error::Failed(format!("no app {name}"))),
                }
            }
            Act::Wheel { turn, .. } => {
                self.scroll = (self.scroll + turn.dy / crate::input::NOTCH).clamp(0, 9);
                Ok(())
            }
            Act::Key { .. }
            | Act::Hold { .. }
            | Act::Drag { .. }
            | Act::Move { .. }
            | Act::Press { .. } => Ok(()),
        }
    }
}

impl Backend for FakeScreen {
    /// As a Linux desktop: the keys that make no character.
    fn holds(&self, key: &str) -> bool {
        crate::keys::keysym_to_hold(key).is_some_and(|s| s >= 0xff00)
    }

    fn user_activity(&self) -> Option<Arc<Activity>> {
        self.with(|s| s.person.clone())
    }

    fn cursor(&self) -> Option<(i32, i32)> {
        self.with(|s| s.cursor)
    }

    fn status(&self) -> BoxFuture<'_, Status> {
        Box::pin(async move { self.with(|s| s.status.clone()) })
    }

    fn shot(&self) -> BoxFuture<'_, Result<Shot>> {
        Box::pin(async move {
            self.with(|s| {
                s.looks += 1;
                match &s.broken {
                    Some(why) => Err(Error::Failed(why.clone())),
                    None => s.shot(),
                }
            })
        })
    }

    fn front(&self) -> BoxFuture<'_, Result<App>> {
        Box::pin(async move { self.with(|s| s.shot().map(|x| x.front)) })
    }

    fn find(&self, name: &str) -> BoxFuture<'_, Vec<Element>> {
        let want = name.to_lowercase();
        Box::pin(async move {
            self.with(|s| {
                s.deep
                    .iter()
                    .filter(|e| e.name.to_lowercase().contains(&want))
                    .cloned()
                    .collect()
            })
        })
    }

    fn act(&self, act: Act) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            self.with(|s| {
                if let Status::NotReady(n) = &s.status {
                    return Err(Error::NotReady(NotReady::new(&n.code)));
                }
                s.acts.push(act.clone());
                let done = s.apply(&act);
                if s.person_after_acts == Some(s.acts.len())
                    && let Some(p) = &s.person
                {
                    p.touch();
                }
                done
            })
        })
    }
}
