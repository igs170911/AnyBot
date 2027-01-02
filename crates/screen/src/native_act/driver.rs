//! The pointer and keys by the driver itself, where we have no input of our own (Windows).

use serde_json::{Value, json};

use crate::backend::{Act, Element, Error, Result};
use crate::input::{Button, NOTCH};
use crate::native::Native;
use crate::native_act::{SELECT_ALL, TO_THE_END};

impl Native {
    async fn call_act(&self, tool: &str, args: Value) -> Result<()> {
        let out = self.cua.call(tool, args).await?;
        // the driver answers a refused action with a normal result that says so
        if out.data.get("effect").and_then(Value::as_str) == Some("refused") {
            return Err(Error::Failed(format!("the driver refused {tool}")));
        }
        Ok(())
    }

    async fn act_driver_key(&self, combo: &str) -> Result<()> {
        let parts: Vec<&str> = combo.split('+').map(str::trim).collect();
        let Some((key, mods)) = parts.split_last() else {
            return Err(Error::Failed(format!("unknown key: {combo}")));
        };
        let args = json!({"scope": "desktop", "key": key, "modifiers": mods});
        self.call_act("press_key", args).await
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
            Act::Key { combo } => self.act_driver_key(&combo).await,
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
            open @ Act::OpenApp { .. } => self.open_as(open).await,
        }
    }

    /// Type `text`, in the field `into` when there is one: instead of what is there when `replace`, else after it
    /// (INV-screen-17).
    async fn type_driver(&self, text: &str, into: Option<&Element>, replace: bool) -> Result<()> {
        let after = !replace && into.is_some_and(crate::act::has_caret);
        let at = into.map(|e| e.rect.center());
        if replace || after {
            // the field is clicked first, and its text selected or the caret taken to its end
            if let Some((x, y)) = at {
                let click =
                    json!({"scope": "desktop", "x": x, "y": y, "button": "left", "count": 1});
                self.call_act("click", click).await?;
            }
            let combo = if replace { SELECT_ALL } else { TO_THE_END }.to_owned();
            self.act_driver_key(&combo).await?;
        }
        let mut args = json!({"scope": "desktop", "text": text});
        // given a point the driver clicks it, which takes the caret away from the end again
        if let Some((x, y)) = at.filter(|_| !after) {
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
