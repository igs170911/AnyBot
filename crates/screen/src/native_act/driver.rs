//! The pointer and keys by the driver itself, where we have no input of our own (Windows).

use serde_json::{Value, json};

use crate::backend::{Act, Element, Error, Result};
use crate::input::{Button, NOTCH};
use crate::native::Native;

impl Native {
    async fn call_act(&self, tool: &str, args: Value) -> Result<()> {
        let out = self.cua.call(tool, args).await?;
        // the driver answers a refused action with a normal result that says so
        if out.data.get("effect").and_then(Value::as_str) == Some("refused") {
            return Err(Error::Failed(format!("the driver refused {tool}")));
        }
        Ok(())
    }

    /// Windows: the driver does it all, in the screen's pixels.
    pub(super) async fn act_driver(&self, act: Act) -> Result<()> {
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
            } => self.type_driver(&text, into.as_ref(), replace).await,
            Act::Key { combo } => {
                let parts: Vec<&str> = combo.split('+').map(str::trim).collect();
                let Some((key, mods)) = parts.split_last() else {
                    return Err(Error::Failed(format!("unknown key: {combo}")));
                };
                let args = json!({"scope": "desktop", "key": key, "modifiers": mods});
                self.call_act("press_key", args).await
            }
            Act::Scroll { at, lines } => self.scroll_driver(at, (0, lines)).await,
            Act::ScrollHorizontal { at, lines } => self.scroll_driver(at, (lines, 0)).await,
            Act::Drag { from, to } => {
                let args = json!({"scope": "desktop", "from_x": from.0, "from_y": from.1,
                    "to_x": to.0, "to_y": to.1});
                self.call_act("drag", args).await
            }
            // the driver has no pointer that stays: moving is nothing, and a press and release is one click
            // (so the live view clicks but cannot drag on Windows)
            Act::Move { .. } | Act::Press { down: true, .. } | Act::Hold { .. } => Ok(()),
            Act::Press {
                at, button, mods, ..
            } => {
                let button = match button {
                    Button::Left => "left",
                    Button::Middle => "middle",
                    Button::Right => "right",
                };
                let args = json!({"scope": "desktop", "x": at.0, "y": at.1,
                    "button": button, "count": 1, "modifier": mods});
                self.call_act("click", args).await
            }
            Act::Wheel { at, turn, .. } => {
                self.scroll_driver(at, (turn.dx / NOTCH, turn.dy / NOTCH))
                    .await
            }
            Act::NextInputMethod => {
                let args = json!({"scope": "desktop", "key": "space", "modifiers": ["meta"]});
                self.call_act("press_key", args).await
            }
            Act::OpenApp {
                name,
                file,
                new_window,
            } => self.open_app(&name, file.as_deref(), new_window).await,
        }
    }

    /// Type `text`, in the field `into` when there is one, instead of what is there when `replace`.
    async fn type_driver(&self, text: &str, into: Option<&Element>, replace: bool) -> Result<()> {
        if replace {
            // the field is clicked by the typing below; its text is selected first so the typing replaces it
            if let Some(e) = into {
                let (x, y) = e.rect.center();
                let click =
                    json!({"scope": "desktop", "x": x, "y": y, "button": "left", "count": 1});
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

    /// Turn the wheel at a point by `(across, down)` notches, the way that turned the most, at least one.
    async fn scroll_driver(&self, at: (i32, i32), (dx, dy): (i32, i32)) -> Result<()> {
        let (by, way) = if dy.abs() >= dx.abs() {
            (dy, if dy < 0 { "up" } else { "down" })
        } else {
            (dx, if dx < 0 { "left" } else { "right" })
        };
        let args = json!({"scope": "desktop", "x": at.0, "y": at.1, "direction": way,
            "amount": by.unsigned_abs().clamp(1, 50)});
        self.call_act("scroll", args).await
    }
}
