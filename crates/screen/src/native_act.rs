//! What the screen does on a computer: the pointer and keys, by our own input
//! where the driver cannot, or by the driver itself.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use crate::backend::{Act, Error, NotReady, Result};
use crate::input::{Button, Input};
use crate::keys::{mods_of, parse_combo};
use crate::native::Native;

/// How far the pointer may be from where it was a moment ago before it counts as someone moving it.
const MOVED: i32 = 2;
/// The pause between the two looks at the pointer.
const LOOK_AGAIN: Duration = Duration::from_millis(120);
/// How long a pointer seen moving is given to come to rest before the Bot says a person is at it.
const SETTLE_AGAIN: Duration = Duration::from_millis(400);
/// Most action timings kept in memory when nobody drains them.
const MAX_PRESSED: usize = 256;

fn far(a: (i32, i32), b: (i32, i32)) -> bool {
    (a.0 - b.0).abs() > MOVED || (a.1 - b.1).abs() > MOVED
}

/// Where the pointer is after `act`, when it moves it.
fn pointer_after(act: &Act) -> Option<(i32, i32)> {
    match act {
        Act::Click { at, .. }
        | Act::Scroll { at, .. }
        | Act::ScrollHorizontal { at, .. }
        | Act::Move { at }
        | Act::Press { at, .. } => Some(*at),
        Act::Drag { to, .. } => Some(*to),
        Act::Type { into: Some(el), .. } => Some(el.rect.center()),
        Act::Type { into: None, .. } | Act::Key { .. } | Act::OpenApp { .. } => None,
    }
}

async fn on_input<T: Send + 'static>(
    input: &Arc<dyn Input>,
    f: impl FnOnce(&dyn Input) -> Result<T> + Send + 'static,
) -> Result<T> {
    let input = input.clone();
    tokio::task::spawn_blocking(move || f(input.as_ref()))
        .await
        .map_err(|e| Error::Failed(e.to_string()))?
}

/// The name of an app on a Mac for the Linux command name a Bot may use (`google-chrome` is "Google Chrome" there).
fn mac_app_name(name: &str) -> &str {
    match name.to_ascii_lowercase().as_str() {
        "google-chrome" | "google-chrome-stable" | "chrome" => "Google Chrome",
        "chromium" | "chromium-browser" => "Chromium",
        "firefox" => "Firefox",
        "microsoft-edge" | "msedge" | "edge" => "Microsoft Edge",
        "brave" | "brave-browser" => "Brave Browser",
        "libreoffice" | "soffice" => "LibreOffice",
        "code" => "Visual Studio Code",
        _ => name,
    }
}

/// The browsers tried, in order, when the one asked for is not installed (the names launchers know them by).
const BROWSERS: &[&str] = &[
    "google-chrome",
    "chromium",
    "chromium-browser",
    "microsoft-edge",
    "brave-browser",
    "firefox",
];

/// The driver's answer for a program this computer does not have.
fn not_installed(why: &str) -> bool {
    why.contains("not an executable") || why.contains("no installed") || why.contains("not found")
}

/// Whether the program `name` (asked for, or a window's program) is a web browser.
pub(crate) fn is_browser(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    BROWSERS.contains(&lower.as_str())
        || ["chrome", "chromium", "browser", "edge", "brave", "firefox"]
            .iter()
            .any(|b| lower.contains(b))
}

/// When `name` is a browser: the other browsers to try; otherwise none.
fn other_browsers(name: &str) -> Vec<&'static str> {
    let lower = name.to_ascii_lowercase();
    if !is_browser(&lower) {
        return Vec::new();
    }
    let mut alternatives = Vec::new();
    for &candidate in BROWSERS {
        let app = if cfg!(target_os = "macos") {
            mac_app_name(candidate)
        } else {
            candidate
        };
        if !app.eq_ignore_ascii_case(name) && !alternatives.contains(&app) {
            alternatives.push(app);
        }
    }
    alternatives
}

impl Native {
    /// FR-scr-17: someone else is moving the mouse, so the Bot waits. Only where the desktop
    /// can say where the pointer is (Hyprland, X11); elsewhere nothing is seen and it goes on.
    async fn user_is_moving(&self) -> bool {
        let Some(input) = self.input.clone() else {
            return false;
        };
        let i = input.clone();
        let Ok(Some(first)) = tokio::task::spawn_blocking(move || i.cursor()).await else {
            return false;
        };
        // the pointer still where our own input left it: nobody touched it, so no second look is needed
        let left = *crate::native::lock(&self.left_at);
        if left.is_some_and(|mine| !far(first, mine)) {
            return false;
        }
        // moved since (or nothing known): it is someone moving it only if it is moving now. A pointer that was moved
        // and left alone is not waited for, or the Bot would wait forever for a place it will never come back to
        tokio::time::sleep(LOOK_AGAIN).await;
        let Ok(Some(second)) = tokio::task::spawn_blocking(move || input.cursor()).await else {
            return false;
        };
        let moving = far(first, second);
        if !moving {
            *crate::native::lock(&self.left_at) = Some(second);
        }
        moving
    }

    /// Whether the window in front is AnyBot's own or of what runs it (a ctrl+c there stops AnyBot), where the desktop
    /// can say whose window it is.
    async fn own_in_front(&self) -> bool {
        let Some(input) = self.input.clone() else {
            return false;
        };
        let pid = tokio::task::spawn_blocking(move || input.front_pid()).await;
        pid.ok().flatten().is_some_and(|p| self.own.contains(&p))
    }

    pub(crate) async fn do_act(&self, act: Act) -> Result<()> {
        #[cfg(target_os = "linux")]
        self.ready_accessibility().await;
        if !matches!(act, Act::OpenApp { .. }) && self.own_in_front().await {
            return Err(Error::NotReady(NotReady::new("own_window")));
        }
        let started = std::time::Instant::now();
        // a pointer seen moving once is looked at again a moment later: only one still moving is a person's hand (in
        // the real desktop evaluation the first `type` after a page changed was stopped as "you are moving the mouse"
        // with nobody at it, 12-11)
        // where the person's input is told from the Bot's own (XInput2) it is waited for before an action starts, not
        // guessed from the pointer here
        let watched = self
            .input
            .as_ref()
            .is_some_and(|i| i.user_activity().is_some());
        let moving = !watched && self.user_is_moving().await && {
            tokio::time::sleep(SETTLE_AGAIN).await;
            self.user_is_moving().await
        };
        let guard = started.elapsed();
        if moving {
            return Err(Error::NotReady(NotReady::new("user_active")));
        }
        let done = self.do_act_now(act).await;
        let ms = |d: Duration| u64::try_from(d.as_millis()).unwrap_or(u64::MAX);
        let all = started.elapsed();
        let mut pressed = crate::native::lock(&self.pressed);
        if pressed.len() >= MAX_PRESSED {
            pressed.remove(0);
        }
        pressed.push((ms(guard), ms(all - guard)));
        done
    }

    /// What the person does in the live view: it is the person who moves the pointer, so nobody is waited for.
    pub(crate) async fn do_act_now(&self, act: Act) -> Result<()> {
        let rests = pointer_after(&act);
        let refocuses = matches!(act, Act::Key { .. } | Act::OpenApp { .. });
        let done = match self.input.clone() {
            Some(input) => self.act_own(&input, act).await,
            None => self.act_driver(act).await,
        };
        // a key or a new program can move the focus, and the compositor takes the pointer along: nothing is known of where it is then
        if done.is_ok() && (rests.is_some() || refocuses) {
            *crate::native::lock(&self.left_at) = rests;
        }
        done
    }

    async fn act_own(&self, input: &Arc<dyn Input>, act: Act) -> Result<()> {
        match act {
            Act::Click {
                at,
                right,
                double,
                mods,
                ..
            } => {
                let button = if right { Button::Right } else { Button::Left };
                let count = if double { 2 } else { 1 };
                let held = mods_of(&mods);
                on_input(input, move |i| i.click(at, button, count, held)).await
            }
            Act::Type {
                text,
                into,
                replace,
            } => self.type_own(input, text, into, replace).await,
            Act::Key { combo } => {
                let c = parse_combo(&combo)
                    .ok_or_else(|| Error::Failed(format!("unknown key: {combo}")))?;
                on_input(input, move |i| i.key(c.mods, c.keysym)).await
            }
            Act::Scroll { at, lines } => on_input(input, move |i| i.scroll(at, lines)).await,
            Act::ScrollHorizontal { at, lines } => {
                on_input(input, move |i| i.scroll_horizontal(at, lines)).await
            }
            Act::Drag { from, to } => on_input(input, move |i| i.drag(from, to)).await,
            Act::Move { at } => on_input(input, move |i| i.pointer(at, None, 0)).await,
            Act::Press {
                at,
                right,
                down,
                mods,
            } => {
                let button = if right { Button::Right } else { Button::Left };
                let held = mods_of(&mods);
                on_input(input, move |i| i.pointer(at, Some((button, down)), held)).await
            }
            Act::OpenApp { name, file } => self.open_app(&name, file.as_deref()).await,
        }
    }

    async fn type_own(
        &self,
        input: &Arc<dyn Input>,
        text: String,
        into: Option<crate::backend::Element>,
        replace: bool,
    ) -> Result<()> {
        // into a named field the text may be pasted: the clipboard is filled before the field is clicked and
        // selected (filling it can drop a selection made before); typed into whatever has the focus, it is not,
        // as that may be a selection made by the step before (the address after ctrl+l)
        let first_line = text.split('\n').next().unwrap_or(&text);
        let restore = match &into {
            Some(_) => self.fill_clipboard_line(&text, first_line).await,
            None => None,
        };
        if let Err(e) = Self::focus_field(input, into, replace).await {
            // the person's clipboard comes back even when the field could not be reached
            if let Some(Some(old)) = restore {
                let _ = self.cua.call("clipboard_write", json!({"text": old})).await;
            }
            return Err(e);
        }
        if let Some(old) = restore {
            return self.paste_lines_and_restore(input, &text, old).await;
        }
        let ime = self.ime;
        on_input(input, move |i| {
            // keys typed one by one go past the person's input method (注音 would turn the letters into other words)
            let restore = ime.and_then(|run| crate::ime::off(&run).map(|r| (run, r)));
            let typed = i.type_text(&text);
            if let Some((run, r)) = restore {
                crate::ime::back(&run, r);
            }
            typed
        })
        .await
    }

    /// Click the field `into` (when named) and select its text when it is to be `replace`d.
    async fn focus_field(
        input: &Arc<dyn Input>,
        into: Option<crate::backend::Element>,
        replace: bool,
    ) -> Result<()> {
        if let Some(el) = into {
            let at = el.rect.center();
            on_input(input, move |i| i.click(at, Button::Left, 1, 0)).await?;
            tokio::time::sleep(Duration::from_millis(120)).await;
        }
        if replace {
            // select all: cmd on a Mac, ctrl elsewhere
            let all = if cfg!(target_os = "macos") {
                "cmd+a"
            } else {
                "ctrl+a"
            };
            let all =
                parse_combo(all).ok_or_else(|| Error::Failed(format!("unknown key: {all}")))?;
            on_input(input, move |i| i.key(all.mods, all.keysym)).await?;
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
        Ok(())
    }

    async fn open_app(&self, name: &str, file: Option<&str>) -> Result<()> {
        let name = if cfg!(target_os = "macos") {
            mac_app_name(name)
        } else {
            name
        };
        let first = self.launch(name, file).await;
        // a browser asked for by a name this computer does not have ("chromium" where Chrome is installed): the
        // browser that is there, rather than failing the whole job
        let Err(Error::Failed(why)) = &first else {
            return first;
        };
        if !not_installed(why) {
            return first;
        }
        let alternatives = other_browsers(name);
        for other in &alternatives {
            if self.launch(other, file).await.is_ok() {
                return Ok(());
            }
        }
        if !alternatives.is_empty() {
            return first;
        }
        // a guessed name ("gnome-calculator", "計算機"): the program this computer has for it, or the ones to choose from
        let apps = tokio::task::spawn_blocking(crate::apps::installed)
            .await
            .unwrap_or_default();
        match crate::apps::find(name, &apps) {
            crate::apps::Found::One(app) => self.launch_path(&app.launch, file).await,
            crate::apps::Found::Many(names) => {
                Err(Error::Failed(crate::words::apps_to_choose(name, &names)))
            }
            crate::apps::Found::Nothing(names) if !names.is_empty() => {
                Err(Error::Failed(crate::words::no_such_app(name, &names)))
            }
            crate::apps::Found::Nothing(_) => first,
        }
    }

    /// Start the program by the command its description gives (`nautilus --new-window`).
    async fn launch_path(&self, launch: &str, file: Option<&str>) -> Result<()> {
        // a Mac's app is started by its name
        if cfg!(target_os = "macos") {
            return self.launch(launch, file).await;
        }
        let mut args = json!({"launch_path": launch});
        if let Some(f) = file {
            args["additional_arguments"] = json!([f]);
        }
        match self.cua.call("launch_app", args).await {
            Ok(_) => Ok(()),
            Err(Error::Failed(why)) if why.contains("could not be confirmed") => Ok(()),
            Err(e) => Err(e),
        }
    }

    async fn launch(&self, name: &str, file: Option<&str>) -> Result<()> {
        let args = match file {
            Some(f) => json!({"name": name, "additional_arguments": [f]}),
            None => json!({"name": name}),
        };
        match self.cua.call("launch_app", args).await {
            Ok(_) => Ok(()),
            Err(Error::Failed(why)) if why.contains("could not be confirmed") => Ok(()),
            Err(e) => Err(e),
        }
    }

    async fn call_act(&self, tool: &str, args: Value) -> Result<()> {
        let out = self.cua.call(tool, args).await?;
        // the driver answers a refused action with a normal result that says so
        if out.data.get("effect").and_then(Value::as_str) == Some("refused") {
            return Err(Error::Failed(format!("the driver refused {tool}")));
        }
        Ok(())
    }

    /// Windows: the driver does it all, in the screen's pixels.
    async fn act_driver(&self, act: Act) -> Result<()> {
        match act {
            Act::Click {
                at,
                right,
                double,
                mods,
                ..
            } => {
                let args = json!({"scope": "desktop", "x": at.0, "y": at.1,
                    "button": if right { "right" } else { "left" },
                    "count": if double { 2 } else { 1 }, "modifier": mods});
                self.call_act("click", args).await
            }
            Act::Type {
                text,
                into,
                replace,
            } => {
                if replace {
                    // the field is clicked by the typing below; its text is selected first so the typing replaces it
                    if let Some(e) = &into {
                        let (x, y) = e.rect.center();
                        let click = json!({"scope": "desktop", "x": x, "y": y, "button": "left", "count": 1});
                        self.call_act("click", click).await?;
                    }
                    let held = if cfg!(target_os = "macos") {
                        "cmd"
                    } else {
                        "ctrl"
                    };
                    let all = json!({"scope": "desktop", "key": "a", "modifiers": [held]});
                    self.call_act("press_key", all).await?;
                }
                let (x, y) = into.map_or((None, None), |e| {
                    let c = e.rect.center();
                    (Some(c.0), Some(c.1))
                });
                let mut args = json!({"scope": "desktop", "text": text});
                if let (Some(x), Some(y)) = (x, y) {
                    args["x"] = json!(x);
                    args["y"] = json!(y);
                }
                self.call_act("type_text", args).await
            }
            Act::Key { combo } => {
                let parts: Vec<&str> = combo.split('+').map(str::trim).collect();
                let Some((key, mods)) = parts.split_last() else {
                    return Err(Error::Failed(format!("unknown key: {combo}")));
                };
                let args = json!({"scope": "desktop", "key": key, "modifiers": mods});
                self.call_act("press_key", args).await
            }
            Act::Scroll { at, lines } => {
                let args = json!({"scope": "desktop", "x": at.0, "y": at.1,
                    "direction": if lines < 0 { "up" } else { "down" },
                    "amount": lines.unsigned_abs().clamp(1, 50)});
                self.call_act("scroll", args).await
            }
            Act::ScrollHorizontal { at, lines } => {
                let args = json!({"scope": "desktop", "x": at.0, "y": at.1,
                    "direction": if lines < 0 { "left" } else { "right" },
                    "amount": lines.unsigned_abs().clamp(1, 50)});
                self.call_act("scroll", args).await
            }
            Act::Drag { from, to } => {
                let args = json!({"scope": "desktop", "from_x": from.0, "from_y": from.1,
                    "to_x": to.0, "to_y": to.1});
                self.call_act("drag", args).await
            }
            // the driver has no pointer that stays: moving is nothing, and a press and release is one click
            // (so the live view clicks but cannot drag on Windows)
            Act::Move { .. } | Act::Press { down: true, .. } => Ok(()),
            Act::Press {
                at, right, mods, ..
            } => {
                let args = json!({"scope": "desktop", "x": at.0, "y": at.1,
                    "button": if right { "right" } else { "left" }, "count": 1, "modifier": mods});
                self.call_act("click", args).await
            }
            Act::OpenApp { name, file } => self.open_app(&name, file.as_deref()).await,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_browser_that_is_not_here_is_replaced_by_the_others_and_nothing_else_is() {
        let others = super::other_browsers("chromium");
        let (chrome, firefox) = if cfg!(target_os = "macos") {
            ("Google Chrome", "Firefox")
        } else {
            ("google-chrome", "firefox")
        };
        assert_eq!(others.first(), Some(&chrome));
        assert!(!others.iter().any(|s| s.eq_ignore_ascii_case("chromium")));
        assert!(super::other_browsers("Google Chrome").contains(&firefox));
        assert!(super::other_browsers("libreoffice").is_empty());
        assert!(super::not_installed(
            "cua-driver: Failed to launch: 'chromium' is not an executable on PATH and matches no installed .desktop application."
        ));
        assert!(!super::not_installed("cua-driver: timed out"));
        assert!(super::is_browser("Google-chrome") && super::is_browser("firefox"));
        assert!(!super::is_browser("Gnome-terminal"));
    }

    #[test]
    fn linux_command_names_become_the_mac_apps() {
        assert_eq!(super::mac_app_name("google-chrome"), "Google Chrome");
        assert_eq!(super::mac_app_name("Firefox"), "Firefox");
        assert_eq!(super::mac_app_name("Safari"), "Safari");
    }
}
