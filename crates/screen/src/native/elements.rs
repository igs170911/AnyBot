//! The elements the driver lists of a window, as this crate keeps them.

use serde_json::Value;

use crate::backend::{Element, Rect};

pub(super) fn int(v: &Value, key: &str) -> i32 {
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
        // scrolled out of its page's sight: its place is where the browser's toolbar or another part of the page is
        if !on
            || super::windows::out_of_sight(e)
            || e.get("enabled").and_then(Value::as_bool) == Some(false)
        {
            continue;
        }
        let text = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let role = text("role").replace('_', " ");
        let mut name = text("label");
        if name.is_empty() {
            name = text("description");
        }
        let held = text("value");
        let mut states = Vec::new();
        for flag in ["focused", "checked", "selected", "expanded"] {
            if e.get(flag).and_then(Value::as_bool) == Some(true) {
                states.push(flag.to_owned());
            }
        }
        let base = format!("{app}|{role}|{name}");
        let n = seen.entry(base.clone()).or_insert(0);
        *n += 1;
        let mut e = Element {
            key: format!("{base}|{n}"),
            role,
            name,
            value: String::new(),
            whole: String::new(),
            rect,
            app: app.to_owned(),
            states,
        };
        crate::values::hold(&mut e, &held);
        out.push(e);
    }
    out
}
