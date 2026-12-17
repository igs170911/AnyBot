//! The screen of this computer: cua-driver sees (screenshot, elements, windows)
//! and our own [`Input`] does the pointer and keys (Linux: the driver cannot press
//! without a compositor plugin; a Mac: the driver presses into one app, missing the
//! Dock, the menu bar and drags). On Windows the driver does both.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use anybot_tools::BoxFuture;
use serde_json::{Value, json};

use crate::backend::{
    Act, App, Backend, Element, Error, NotReady, Rect, Result, Shot, Status, WindowInfo,
};
use crate::cua::Cua;
use crate::frame::Frame;
use crate::input::Input;
use crate::shoot::Shoot;

/// What sees and drives this computer's screen.
pub struct Native {
    pub(crate) cua: Cua,
    /// Our own pointer and keys; `None` when the driver presses things itself.
    pub(crate) input: Option<Arc<dyn Input>>,
    pub(crate) screen: Mutex<(i32, i32)>,
    scratch: PathBuf,
    /// A quick way to look at the whole screen (for the live view); without it the driver's screenshot is used.
    shooter: Option<Arc<dyn Shoot>>,
    /// Whether to ask the driver which system permissions the app has (macOS).
    permissions: bool,
    /// Milliseconds each action spent waiting to see the user is not moving the mouse, and pressing, since the log was last taken
    /// (#533: the evaluation splits a step's time).
    pub(crate) pressed: Mutex<Vec<(u64, u64)>>,
    /// Where our own input last left the pointer: if it is somewhere else now, someone moved it (FR-scr-17).
    pub(crate) left_at: Mutex<Option<(i32, i32)>>,
    /// This program and what runs it (its terminal, tmux…): their windows are never pressed into.
    pub(crate) own: Vec<u32>,
    /// Whether fields' text is read from the desktop's accessibility tree (a real desktop; not a test's fake driver).
    fields: bool,
    /// How the person's input method is put aside while typing key by key ([`crate::ime`]); `None`: it is not.
    pub(crate) ime: Option<crate::ime::Runner>,
    a11y: tokio::sync::Mutex<read::A11y>,
    /// What was read of the windows behind the one in front, used again while their part of the screen is unchanged.
    behind: Mutex<read::Behind>,
    /// A second driver conversation: the windows behind are read on it while the one in front is read on `cua`.
    side: Cua,
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failed(why: impl std::fmt::Display) -> Error {
    Error::Failed(why.to_string())
}

/// A screenshot file of the driver as pixels.
pub(crate) fn decode_png(bytes: &[u8]) -> Result<Frame> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    // a picture with few colours (an empty virtual desktop) comes with a palette: its pixels are spelled out
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(failed)?;
    let mut buf = vec![
        0;
        reader
            .output_buffer_size()
            .ok_or_else(|| failed("png too big"))?
    ];
    let info = reader.next_frame(&mut buf).map_err(failed)?;
    let px = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => px.to_vec(),
        png::ColorType::Rgb => px
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::Grayscale => px.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => px
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        png::ColorType::Indexed => return Err(failed("indexed png")),
    };
    Ok(Frame {
        w: info.width,
        h: info.height,
        rgba,
    })
}

fn int(v: &Value, key: &str) -> i32 {
    v.get(key)
        .and_then(Value::as_f64)
        .map_or(0, |f| f.round() as i32)
}

/// The elements a window state lists, in the screen's pixels (the driver already reports them there).
pub(crate) fn elements_of(state: &Value, app: &str, screen: (i32, i32)) -> Vec<Element> {
    let Some(list) = state.get("elements").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut seen: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
    let mut out = Vec::new();
    for e in list {
        let Some(f) = e.get("frame") else { continue };
        let rect = Rect {
            x: int(f, "x"),
            y: int(f, "y"),
            w: int(f, "w"),
            h: int(f, "h"),
        };
        let on = rect.w > 0
            && rect.h > 0
            && rect.x < screen.0.max(1)
            && rect.y < screen.1.max(1)
            && rect.x + rect.w > 0
            && rect.y + rect.h > 0;
        if !on || e.get("enabled").and_then(Value::as_bool) == Some(false) {
            continue;
        }
        let text = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let role = text("role").replace('_', " ");
        let mut name = text("label");
        if name.is_empty() {
            name = text("description");
        }
        let mut states = Vec::new();
        for flag in ["focused", "checked", "selected", "expanded"] {
            if e.get(flag).and_then(Value::as_bool) == Some(true) {
                states.push(flag.to_owned());
            }
        }
        let base = format!("{app}|{role}|{name}");
        let n = seen.entry(base.clone()).or_insert(0);
        *n += 1;
        out.push(Element {
            key: format!("{base}|{n}"),
            role,
            name,
            value: text("value"),
            rect,
            app: app.to_owned(),
            states,
        });
    }
    out
}

/// Which window of the driver's list is the one in front.
pub(crate) fn pick_window(windows: &Value, front: &App) -> Option<(i64, i64)> {
    let list = windows.get("windows")?.as_array()?;
    let named = |w: &&Value| {
        let name = w.get("app_name").and_then(Value::as_str).unwrap_or("");
        let title = w.get("title").and_then(Value::as_str).unwrap_or("");
        w.get("pid").is_some_and(|p| !p.is_null())
            && w.get("is_on_screen").and_then(Value::as_bool) != Some(false)
            && (name == front.program || (!front.title.is_empty() && title.contains(&front.title)))
    };
    // the window whose title the front app reports is the one in focus; z order only breaks a tie
    let rank = |w: &&Value| {
        let title = w.get("title").and_then(Value::as_str).unwrap_or("");
        let wanted = !front.title.is_empty();
        (
            wanted && title == front.title,
            wanted && title.contains(&front.title),
            w.get("z_index").and_then(Value::as_i64).unwrap_or(-1),
        )
    };
    let best = list.iter().filter(named).max_by_key(rank)?;
    Some((best.get("pid")?.as_i64()?, best.get("window_id")?.as_i64()?))
}

impl Native {
    /// `input` is how to press things when the driver cannot; `scratch` holds the driver's screenshot files.
    pub fn new(cua: Cua, input: Option<Arc<dyn Input>>, scratch: PathBuf) -> Self {
        Self {
            side: cua.twin(),
            cua,
            input,
            screen: Mutex::new((0, 0)),
            scratch,
            shooter: None,
            permissions: false,
            pressed: Mutex::new(Vec::new()),
            left_at: Mutex::new(None),
            own: crate::own::ours(),
            fields: false,
            ime: None,
            a11y: tokio::sync::Mutex::default(),
            behind: Mutex::default(),
        }
    }

    /// Read what fields hold from the desktop's accessibility tree, and switch the tree on when the desktop has it off.
    #[must_use]
    pub fn reading_fields(mut self) -> Self {
        self.fields = true;
        self
    }

    /// Put the person's input method aside while typing key by key (their own desktop; a Bot's own has none, and a test
    /// must not switch the developer's).
    #[must_use]
    pub fn minding_input_method(self) -> Self {
        self.input_method_by(crate::ime::desktop)
    }

    /// The same, running the desktop's programs (`ibus`, `fcitx5-remote`) with `run` (a test's stand-in).
    #[must_use]
    #[doc(hidden)]
    pub fn input_method_by(mut self, run: crate::ime::Runner) -> Self {
        self.ime = cfg!(target_os = "linux").then_some(run);
        self
    }

    /// The screen is known to be `w`×`h` (an own desktop's), so the quick look is used from the first one on.
    #[must_use]
    pub fn sized(self, w: i32, h: i32) -> Self {
        *lock(&self.screen) = (w, h);
        if let Some(i) = &self.input {
            i.set_screen(w, h);
        }
        self
    }

    /// Look at the screen for the live view with `shooter` instead of the driver's screenshot, which takes much longer.
    #[must_use]
    pub fn with_shooter(mut self, shooter: Option<Arc<dyn Shoot>>) -> Self {
        self.shooter = shooter;
        self
    }

    /// The screen for the live view: the quick look when there is one, in the size the driver reports the screen in
    /// (a scaled desktop copies more pixels than it has points), else the driver's screenshot.
    async fn live_frame(&self) -> Result<Frame> {
        let known = *lock(&self.screen);
        let Some(shooter) = self.shooter.clone().filter(|_| known.0 > 0 && known.1 > 0) else {
            return self.desktop().await;
        };
        let shot = tokio::task::spawn_blocking(move || shooter.shoot()).await;
        let Ok(Ok(frame)) = shot else {
            return self.desktop().await;
        };
        let (w, h) = (
            u32::try_from(known.0).unwrap_or(1),
            u32::try_from(known.1).unwrap_or(1),
        );
        Ok(if (frame.w, frame.h) == (w, h) {
            frame
        } else {
            frame.resized(w, h)
        })
    }

    /// For each action since this was last asked: the milliseconds spent checking the mouse, and pressing.
    pub fn take_pressed(&self) -> Vec<(u64, u64)> {
        std::mem::take(&mut *lock(&self.pressed))
    }

    /// The driver, to ask what it was used for.
    pub fn driver(&self) -> &Cua {
        &self.cua
    }

    /// Which way the pointer and keys are pressed (`wlr`, `x11`), or `cua` when the driver does it.
    pub fn presser(&self) -> &'static str {
        self.input.as_ref().map_or("cua", |i| i.name())
    }

    /// Say the screen is not ready while the system permissions of the app are not given (macOS:
    /// Accessibility and Screen Recording, which only the user can switch on).
    #[must_use]
    pub fn checking_permissions(mut self, on: bool) -> Self {
        self.permissions = on;
        self
    }

    /// The permissions the driver says are missing, as a reason; `None` when all are given or
    /// the driver cannot say.
    async fn missing_permissions(&self) -> Option<NotReady> {
        let out = self
            .cua
            .call("check_permissions", json!({"prompt": false}))
            .await
            .ok()?;
        let missing = crate::mac_access::missing_in(&out.data);
        crate::mac_access::reason(&missing, crate::mac_access::app_name().as_deref())
    }

    pub(crate) async fn windows(&self) -> Result<Value> {
        Ok(self.cua.call("list_windows", json!({})).await?.data)
    }

    pub(crate) async fn front_app(&self) -> Result<App> {
        if let Some(input) = self.input.clone()
            && let Ok(Some(app)) = tokio::task::spawn_blocking(move || input.front()).await
        {
            return Ok(app);
        }
        // the driver's list has no stacking order on some desktops: the last one on screen is the best guess
        let w = self.windows().await?;
        let list = w.get("windows").and_then(Value::as_array);
        let top = list.and_then(|l| {
            l.iter()
                .filter(|w| w.get("is_on_screen").and_then(Value::as_bool) == Some(true))
                .max_by_key(|w| w.get("z_index").and_then(Value::as_i64).unwrap_or(-1))
        });
        let text = |k: &str| {
            top.and_then(|t| t.get(k))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        Ok(App {
            program: text("app_name"),
            title: text("title"),
        })
    }

    async fn scratch_file(&self, name: &str) -> Result<PathBuf> {
        tokio::fs::create_dir_all(&self.scratch)
            .await
            .map_err(failed)?;
        Ok(self.scratch.join(name))
    }

    async fn desktop(&self) -> Result<Frame> {
        let file = self.scratch_file("desktop.png").await?;
        let out = self
            .cua
            .call(
                "get_desktop_state",
                json!({"screenshot_out_file": file.to_string_lossy()}),
            )
            .await?;
        let bytes = tokio::fs::read(&file).await.map_err(failed)?;
        let _ = tokio::fs::remove_file(&file).await;
        let frame = decode_png(&bytes)?;
        let size = (
            out.data
                .get("screen_width")
                .and_then(Value::as_i64)
                .and_then(|v| i32::try_from(v).ok())
                .unwrap_or(frame.w as i32),
            out.data
                .get("screen_height")
                .and_then(Value::as_i64)
                .and_then(|v| i32::try_from(v).ok())
                .unwrap_or(frame.h as i32),
        );
        *lock(&self.screen) = size;
        if let Some(i) = &self.input {
            i.set_screen(size.0, size.1);
        }
        Ok(frame)
    }

    async fn look(&self, frame: Option<Frame>) -> Result<Shot> {
        // the picture is the quick one when there is one: the driver's screenshot is a file written and read back
        let frame = match frame {
            Some(f) => f,
            None => self.live_frame().await?,
        };
        let mut front = self.front_app().await?;
        let elements = self.elements(&front, &frame).await;
        // a window's title follows a moment after what changed it (a page copying a field into its title): the one
        // after the elements were read is the one they go with (#538)
        if let Ok(after) = self.front_app().await
            && after.program == front.program
        {
            front = after;
        }
        Ok(Shot {
            frame,
            elements,
            front,
        })
    }
}

impl Backend for Native {
    fn status(&self) -> BoxFuture<'_, Status> {
        Box::pin(async move {
            if self.permissions
                && let Some(missing) = self.missing_permissions().await
            {
                // the driver keeps its answer until it starts again: the next look asks a new one
                self.cua.close().await;
                return Status::NotReady(missing);
            }
            match self.cua.call("list_windows", json!({})).await {
                Ok(_) => Status::Ready,
                Err(Error::NotReady(n)) => Status::NotReady(n),
                Err(Error::Failed(why)) => {
                    Status::NotReady(NotReady::with("driver_failed", json!({"why": why})))
                }
            }
        })
    }

    fn shot(&self) -> BoxFuture<'_, Result<Shot>> {
        Box::pin(self.look(None))
    }

    fn shot_of(&self, frame: Frame) -> BoxFuture<'_, Result<Shot>> {
        // only a quick picture in the size the elements are reported in will do
        let known = *lock(&self.screen);
        let fits = self.shooter.is_some()
            && i64::from(frame.w) == i64::from(known.0)
            && i64::from(frame.h) == i64::from(known.1);
        Box::pin(self.look(fits.then_some(frame)))
    }

    fn front(&self) -> BoxFuture<'_, Result<App>> {
        Box::pin(self.front_app())
    }

    fn front_rect(&self, front: &App) -> BoxFuture<'_, Option<Rect>> {
        let front = front.clone();
        Box::pin(async move { self.window_rect(&front).await })
    }

    fn cursor(&self) -> Option<(i32, i32)> {
        self.input.as_ref().and_then(|i| i.cursor())
    }

    fn act(&self, act: Act) -> BoxFuture<'_, Result<()>> {
        Box::pin(self.do_act(act))
    }

    fn act_by_person(&self, act: Act) -> BoxFuture<'_, Result<()>> {
        Box::pin(self.do_act_now(act))
    }

    fn find(&self, name: &str) -> BoxFuture<'_, Vec<Element>> {
        let name = name.to_owned();
        Box::pin(async move { self.find_named(&name).await })
    }

    fn live(&self) -> BoxFuture<'_, Result<Frame>> {
        Box::pin(self.live_frame())
    }

    fn live_size(&self) -> BoxFuture<'_, Option<(u32, u32)>> {
        let (w, h) = *lock(&self.screen);
        let size = u32::try_from(w).ok().zip(u32::try_from(h).ok());
        Box::pin(async move { size.filter(|(w, h)| *w > 0 && *h > 0) })
    }

    fn recheck(&self) -> BoxFuture<'_, Status> {
        Box::pin(async move {
            self.cua.close().await;
            let status = self.status().await;
            // the user asked to fix it: macOS shows its request again and the page with the switch opens
            if let Status::NotReady(why) = &status
                && why.code == "mac_permission"
            {
                crate::mac_access::show(&why.params);
            }
            status
        })
    }

    fn windows(&self) -> BoxFuture<'_, Vec<WindowInfo>> {
        Box::pin(async move {
            let Ok(listed) = self.windows().await else {
                return Vec::new();
            };
            let front = self.front_app().await.ok();
            let mut wins = read::windows_of(&listed);
            wins.sort_by_key(|w| std::cmp::Reverse(w.z));
            wins.into_iter()
                .filter(|w| !w.app.is_empty() || !w.title.is_empty())
                .take(8)
                .map(|w| {
                    let active = front.as_ref().is_some_and(|f| {
                        f.program == w.app && (f.title.is_empty() || f.title == w.title)
                    });
                    WindowInfo {
                        app: w.app,
                        title: w.title,
                        active,
                    }
                })
                .collect()
        })
    }
}

mod read;
mod visible;

#[cfg(test)]
mod bug_props_tests;
#[cfg(test)]
mod tests;
