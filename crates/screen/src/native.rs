//! The screen of this computer: cua-driver sees (screenshot, elements, windows)
//! and our own [`Input`] does the pointer and keys (Linux: the driver cannot press
//! without a compositor plugin; a Mac: the driver presses into one app, missing the
//! Dock, the menu bar and drags). On Windows the driver does both.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use anybot_tools::BoxFuture;
use serde_json::{Value, json};

use crate::backend::{Act, App, Backend, Element, Error, NotReady, Rect, Result, Shot, Status};
use crate::cua::Cua;
use crate::frame::Frame;
use crate::input::Input;
use crate::shoot::Shoot;

/// The most elements one read of a window's tree gives, and the most milliseconds it may take: every action reads it once,
/// and a page's whole tree takes over a second (#533).
const WALK_ELEMENTS: u32 = 120;
const WALK_MS: u32 = 500;
/// The budget of the one read again when the first ran out of time: a busy program (a page retitling itself after
/// long typing) can take longer, and a cut tree would drop the elements it did not reach.
const WALK_MS_SLOW: u32 = 3000;

/// The driver stopped walking the tree because its time ran out: what it gave is only the first part of the window.
pub(crate) fn cut_by_time(state: &Value) -> bool {
    state.get("truncation_reason").and_then(Value::as_str) == Some("timeout")
}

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
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failed(why: impl std::fmt::Display) -> Error {
    Error::Failed(why.to_string())
}

/// A screenshot file of the driver as pixels.
pub(crate) fn decode_png(bytes: &[u8]) -> Result<Frame> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .map_err(failed)?;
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
    let best = list
        .iter()
        .filter(named)
        .max_by_key(|w| w.get("z_index").and_then(Value::as_i64).unwrap_or(-1))?;
    Some((best.get("pid")?.as_i64()?, best.get("window_id")?.as_i64()?))
}

impl Native {
    /// `input` is how to press things when the driver cannot; `scratch` holds the driver's screenshot files.
    pub fn new(cua: Cua, input: Option<Arc<dyn Input>>, scratch: PathBuf) -> Self {
        Self {
            cua,
            input,
            screen: Mutex::new((0, 0)),
            scratch,
            shooter: None,
            permissions: false,
            pressed: Mutex::new(Vec::new()),
            left_at: Mutex::new(None),
            own: crate::own::ours(),
        }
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

    async fn windows(&self) -> Result<Value> {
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

    async fn elements(&self, front: &App, screen: (i32, i32)) -> Vec<Element> {
        let Ok(windows) = self.windows().await else {
            return Vec::new();
        };
        let Some((pid, id)) = pick_window(&windows, front) else {
            return Vec::new();
        };
        // the tree only: the window's own screenshot is a second picture nobody uses (#533)
        let read = |ms: u32| {
            let args = json!({"pid": pid, "window_id": id, "tree_format": "elements",
                "include_screenshot": false, "max_elements": WALK_ELEMENTS, "timeout_ms": ms});
            self.cua.call("get_window_state", args)
        };
        let mut state = read(WALK_MS).await;
        // a tree cut short by the time limit is not believed: what it did not reach would count as gone (and its
        // numbers and names could not be used), so it is read once more with more time
        if state.as_ref().is_ok_and(|s| cut_by_time(&s.data)) {
            state = read(WALK_MS_SLOW).await;
        }
        state.map_or_else(
            |_| Vec::new(),
            |s| elements_of(&s.data, &front.program, screen),
        )
    }

    async fn look(&self, frame: Option<Frame>) -> Result<Shot> {
        // the picture is the quick one when there is one: the driver's screenshot is a file written and read back
        let frame = match frame {
            Some(f) => f,
            None => self.live_frame().await?,
        };
        let mut front = self.front_app().await?;
        let screen = (frame.w as i32, frame.h as i32);
        let elements = self.elements(&front, screen).await;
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

    fn act(&self, act: Act) -> BoxFuture<'_, Result<()>> {
        Box::pin(self.do_act(act))
    }

    fn act_by_person(&self, act: Act) -> BoxFuture<'_, Result<()>> {
        Box::pin(self.do_act_now(act))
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_of(color: png::ColorType, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, 1, 1);
        enc.set_color(color);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().expect("header");
        w.write_image_data(data).expect("data");
        w.finish().expect("finish");
        out
    }

    #[test]
    fn every_png_color_type_becomes_rgba_pixels() {
        let rgb = decode_png(&png_of(png::ColorType::Rgb, &[1, 2, 3])).expect("rgb");
        assert_eq!(rgb.rgba, vec![1, 2, 3, 255]);
        let rgba = decode_png(&png_of(png::ColorType::Rgba, &[1, 2, 3, 4])).expect("rgba");
        assert_eq!(rgba.rgba, vec![1, 2, 3, 4]);
        let gray = decode_png(&png_of(png::ColorType::Grayscale, &[9])).expect("gray");
        assert_eq!(gray.rgba, vec![9, 9, 9, 255]);
        let ga = decode_png(&png_of(png::ColorType::GrayscaleAlpha, &[9, 7])).expect("ga");
        assert_eq!(ga.rgba, vec![9, 9, 9, 7]);
        assert_eq!((gray.w, gray.h), (1, 1));
        assert!(decode_png(b"not a png").is_err());
    }

    #[test]
    fn an_indexed_picture_is_refused() {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, 1, 1);
        enc.set_color(png::ColorType::Indexed);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_palette(vec![1, 2, 3]);
        let mut w = enc.write_header().expect("header");
        w.write_image_data(&[0]).expect("data");
        w.finish().expect("finish");
        assert!(decode_png(&out).is_err());
    }

    #[test]
    fn only_enabled_elements_on_the_screen_with_a_frame_are_listed_and_a_description_names_one() {
        let state = json!({"elements": [
            {"role": "push_button", "description": "Save", "frame": {"x": 1, "y": 2, "w": 3, "h": 4}},
            {"role": "x", "label": "no frame"},
            {"role": "x", "label": "off", "frame": {"x": 5000, "y": 0, "w": 3, "h": 4}},
            {"role": "x", "label": "disabled", "enabled": false, "frame": {"x": 1, "y": 2, "w": 3, "h": 4}},
        ]});
        let list = elements_of(&state, "app", (100, 100));
        assert_eq!(list.len(), 1);
        assert_eq!(
            (list[0].name.as_str(), list[0].role.as_str()),
            ("Save", "push button")
        );
        assert!(elements_of(&json!({}), "app", (1, 1)).is_empty());
    }

    #[test]
    fn only_a_walk_stopped_by_its_time_limit_is_read_again() {
        assert!(cut_by_time(
            &json!({"truncated": true, "truncation_reason": "timeout"})
        ));
        assert!(!cut_by_time(
            &json!({"truncated": true, "truncation_reason": "max_elements"})
        ));
        assert!(!cut_by_time(&json!({"truncated": false})));
    }
}
