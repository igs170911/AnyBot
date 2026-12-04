//! The actions that do something to the screen, one function each. Every one
//! looks first, tells the permission gate what it is about to do to which
//! program and which text (FR-scr-10), and only then sends it to the backend.
//! A point is judged by the element that is there now, not by an old look
//! (FR-scr-12).

use anybot_tools::ToolContext;
use serde_json::Value;

use crate::backend::{Act, App};
use crate::screen::{Facts, Screen, Seen, said};
use crate::table::Numbered;
use crate::words;

/// Longest scroll in one action (FR-scr, wiki 84: 1 to 20 notches).
const MAX_SCROLL: i64 = 20;
/// How long `open_app` waits for the program to come to the front.
const OPEN_WAIT: std::time::Duration = std::time::Duration::from_millis(2500);

pub(crate) fn int(args: &Value, key: &str) -> Option<i64> {
    args.get(key).and_then(Value::as_i64)
}

pub(crate) fn text<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

/// Where an action lands: the element there, and the point in screen pixels.
pub(crate) struct Hit {
    pub el: Option<Numbered>,
    pub at: (i32, i32),
}

impl Hit {
    fn describe(&self) -> String {
        match &self.el {
            Some(e) if !e.el.name.is_empty() => format!("「{}」[{}]", e.el.name, e.n),
            Some(e) => format!("[{}]", e.n),
            None => format!("({}, {})", self.at.0, self.at.1),
        }
    }
}

fn native(seen: &Seen, v: i64) -> i32 {
    (v as f64 * seen.scale).round() as i32
}

/// The element or point the arguments name, with `prefix` (`` or `to_`) in front of `id`, `name`, `x`, `y`.
pub(crate) fn pick(seen: &Seen, args: &Value, prefix: &str) -> Result<Hit, String> {
    let key = |k: &str| format!("{prefix}{k}");
    if let Some(n) = int(args, &key("id")) {
        let found = u32::try_from(n).ok().and_then(|n| seen.view.by_number(n));
        let e = found.ok_or_else(|| words::no_such_number(u32::try_from(n).unwrap_or(0)))?;
        return Ok(Hit {
            at: e.el.rect.center(),
            el: Some(e.clone()),
        });
    }
    if let Some(name) = text(args, &key("name")) {
        let found = seen.view.by_name(name);
        return match found.as_slice() {
            [] => Err(words::no_such_name(name)),
            [one] => Ok(Hit {
                at: one.el.rect.center(),
                el: Some((*one).clone()),
            }),
            many => {
                let names: Vec<String> = many
                    .iter()
                    .map(|e| format!("[{}]{}", e.n, e.el.name))
                    .collect();
                Err(words::many_names(name, &names))
            }
        };
    }
    match (int(args, &key("x")), int(args, &key("y"))) {
        (Some(x), Some(y)) => {
            let at = (native(seen, x), native(seen, y));
            let (w, h) = (seen.shot.frame.w, seen.shot.frame.h);
            if at.0 < 0
                || at.1 < 0
                || at.0 >= i32::try_from(w).unwrap_or(0)
                || at.1 >= i32::try_from(h).unwrap_or(0)
            {
                return Err(words::nothing_there(x, y));
            }
            Ok(Hit {
                el: seen.view.at(at.0, at.1).cloned(),
                at,
            })
        }
        _ => Err(words::NEED_TARGET.to_owned()),
    }
}

fn has_target(args: &Value) -> bool {
    ["id", "name", "x"].iter().any(|k| args.get(*k).is_some())
}

fn facts(seen: &Seen, hit: &Hit) -> Facts {
    let front = &seen.shot.front;
    let from_element = hit
        .el
        .as_ref()
        .map(|e| e.el.app.clone())
        .filter(|a| !a.is_empty());
    Facts {
        app: from_element.unwrap_or_else(|| front.program.clone()),
        title: front.title.clone(),
        text: hit
            .el
            .as_ref()
            .map(|e| e.el.name.clone())
            .unwrap_or_default(),
    }
}

/// The program in front now, which must be the one this Bot last saw (FR-scr-6).
async fn in_front(s: &Screen, ctx: &ToolContext) -> Result<App, String> {
    let then = s.last_front(ctx.bot_id).ok_or(words::NO_LOOK_YET)?;
    let now = s.front().await?;
    if now.program == then.program {
        Ok(now)
    } else {
        Err(words::not_in_front(&now.program, &then.program))
    }
}

/// Ask about `front` with no text, for what goes to whatever is in front.
async fn ask_front(s: &Screen, ctx: &ToolContext, front: &App) -> Result<(), String> {
    let f = Facts {
        app: front.program.clone(),
        title: front.title.clone(),
        text: String::new(),
    };
    s.ask(ctx, "operate", &f).await
}

async fn send(s: &Screen, act: Act) -> Result<(), String> {
    s.backend.act(act).await.map_err(|e| said(&e))
}

async fn click(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<String, String> {
    let seen = s.look(ctx).await?;
    let hit = pick(&seen, args, "")?;
    s.ask(ctx, "operate", &facts(&seen, &hit)).await?;
    let mods = args
        .get("mods")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let (right, double) = (
        text(args, "button") == Some("right"),
        args.get("double").and_then(Value::as_bool) == Some(true),
    );
    let what = hit.describe();
    send(
        s,
        Act::Click {
            at: hit.at,
            element: hit.el.map(|e| e.el),
            right,
            double,
            mods,
        },
    )
    .await?;
    Ok(words::done(&words::clicked(&what, right, double)))
}

async fn type_text(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<String, String> {
    let typed = text(args, "text").ok_or(words::NEED_TEXT)?.to_owned();
    if has_target(args) {
        let seen = s.look(ctx).await?;
        let hit = pick(&seen, args, "")?;
        s.ask(ctx, "operate", &facts(&seen, &hit)).await?;
        let what = hit.describe();
        send(
            s,
            Act::Type {
                text: typed,
                into: hit.el.map(|e| e.el),
            },
        )
        .await?;
        return Ok(words::done(&words::typed_into(&what)));
    }
    let front = in_front(s, ctx).await?;
    ask_front(s, ctx, &front).await?;
    send(
        s,
        Act::Type {
            text: typed,
            into: None,
        },
    )
    .await?;
    Ok(words::done(&words::typed_front(&front.program)))
}

async fn key(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<String, String> {
    let combo = text(args, "key").ok_or(words::NEED_KEY)?.to_owned();
    let front = in_front(s, ctx).await?;
    ask_front(s, ctx, &front).await?;
    send(
        s,
        Act::Key {
            combo: combo.clone(),
        },
    )
    .await?;
    Ok(words::done(&words::pressed(&combo, &front.program)))
}

async fn scroll(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<String, String> {
    let seen = s.look(ctx).await?;
    let hit = if has_target(args) {
        pick(&seen, args, "")?
    } else {
        let f = &seen.shot.frame;
        let at = (
            i32::try_from(f.w / 2).unwrap_or(0),
            i32::try_from(f.h / 2).unwrap_or(0),
        );
        Hit {
            el: seen.view.at(at.0, at.1).cloned(),
            at,
        }
    };
    s.ask(ctx, "operate", &facts(&seen, &hit)).await?;
    let amount = int(args, "amount").unwrap_or(3).clamp(1, MAX_SCROLL);
    let up = text(args, "direction") == Some("up");
    let lines = i32::try_from(if up { -amount } else { amount }).unwrap_or(0);
    send(s, Act::Scroll { at: hit.at, lines }).await?;
    Ok(words::done(&words::scrolled(up, amount)))
}

async fn drag(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<String, String> {
    let seen = s.look(ctx).await?;
    let (from, to) = (pick(&seen, args, "")?, pick(&seen, args, "to_")?);
    s.ask(ctx, "operate", &facts(&seen, &from)).await?;
    let what = words::dragged(&from.describe(), &to.describe());
    send(
        s,
        Act::Drag {
            from: from.at,
            to: to.at,
        },
    )
    .await?;
    Ok(words::done(&what))
}

/// The absolute path of a file to open, after the permission gate allowed reading it
/// (the same rules as the read tool). A web address (`https://…`) goes to the program as it is, so
/// "open the browser on this page" is one `open_app`; a `file://` address is the path it names (#514).
async fn readable_file(s: &Screen, ctx: &ToolContext, raw: &str) -> Result<String, String> {
    if raw.starts_with("http://") || raw.starts_with("https://") {
        return Ok(raw.to_owned());
    }
    let raw = raw.strip_prefix("file://").unwrap_or(raw);
    s.ask_read(ctx, raw).await?;
    let home = std::env::home_dir().unwrap_or_default();
    let work = anybot_tools::paths::work_dir(&ctx.db, ctx.bot_id, &home).await;
    let path = anybot_tools::paths::real_path(raw, &home, &work);
    Ok(path.to_string_lossy().into_owned())
}

async fn open_app(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<String, String> {
    let name = text(args, "app").ok_or(words::NEED_APP)?.to_owned();
    let file = match text(args, "file") {
        Some(raw) => Some(readable_file(s, ctx, raw).await?),
        None => None,
    };
    let f = Facts {
        app: name.to_lowercase(),
        title: String::new(),
        text: String::new(),
    };
    s.ask(ctx, "operate", &f).await?;
    send(
        s,
        Act::OpenApp {
            name: name.clone(),
            file,
        },
    )
    .await?;
    let end = std::time::Instant::now() + OPEN_WAIT;
    loop {
        let front = s.front().await?;
        if front.program.to_lowercase().contains(&name.to_lowercase()) {
            return Ok(words::done(&words::opened(&name)));
        }
        if std::time::Instant::now() >= end {
            return Ok(words::opened_not_front(&name, &front.program));
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
}

/// Do one action named by `action` with `args`, and say what was done.
pub(crate) async fn step(
    s: &Screen,
    ctx: &ToolContext,
    action: &str,
    args: &Value,
) -> Result<String, String> {
    match action {
        "click" => click(s, ctx, args).await,
        "type" => type_text(s, ctx, args).await,
        "key" => key(s, ctx, args).await,
        "scroll" => scroll(s, ctx, args).await,
        "drag" => drag(s, ctx, args).await,
        "open_app" => open_app(s, ctx, args).await,
        _ => Err(words::NO_ACTION.to_owned()),
    }
}
