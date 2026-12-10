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
/// How long `open_app` waits for the program's window (a cold LibreOffice takes ten seconds and more).
const OPEN_WAIT: std::time::Duration = std::time::Duration::from_secs(20);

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
    pub(crate) fn describe(&self) -> String {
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

/// Where an action points is still what the kept look saw there when the pixels of that place are (nearly) the same now:
/// the element's own box, or a small square around a bare point (#538: one element is checked, not the whole window).
fn unchanged(kept: &crate::backend::Shot, now: &crate::frame::Frame, hit: &Hit) -> bool {
    const AROUND: i32 = 24;
    let place = hit.el.as_ref().map_or(
        crate::backend::Rect {
            x: hit.at.0 - AROUND,
            y: hit.at.1 - AROUND,
            w: AROUND * 2,
            h: AROUND * 2,
        },
        |e| e.el.rect,
    );
    kept.frame.nearly_in(now, Some(place))
}

/// A look and where the arguments point in it. The last look is used while the place pointed at looks the same now;
/// else, or when the number or name is not in it, the elements are read again (#538), so an old number never lands on
/// what is there now and a kept look never makes something fail that is on the screen.
pub(crate) async fn aim(
    s: &Screen,
    ctx: &ToolContext,
    args: &Value,
    two: bool,
) -> Result<(Seen, Hit, Option<Hit>), String> {
    // a number is only the one of a list this Bot was given: with no look yet it is a guess, not an element
    if ["id", "to_id"].iter().any(|k| args.get(*k).is_some()) && s.last_front(ctx.bot_id).is_none()
    {
        return Err(words::NO_LOOK_YET.to_owned());
    }
    let both = |seen: &Seen| -> Result<(Hit, Option<Hit>), String> {
        let hit = pick(seen, args, "")?;
        let to = if two {
            Some(pick(seen, args, "to_")?)
        } else {
            None
        };
        Ok((hit, to))
    };
    if let Some(kept) = s.kept().await
        && let Ok(now) = s.glance().await
    {
        let seen = s.see(ctx, kept.clone()).await;
        if let Ok((hit, to)) = both(&seen)
            && unchanged(&kept, &now, &hit)
            && to.as_ref().is_none_or(|t| unchanged(&kept, &now, t))
        {
            return Ok((seen, hit, to));
        }
    }
    let seen = s.look_again(ctx).await?;
    let (hit, to) = both(&seen)?;
    Ok((seen, hit, to))
}

/// Whether `e` is a field of one line (an entry, a password, a search box), whose text a person replaces by selecting
/// it all first; not a document or a cell of text, where select-all takes the whole thing.
pub(crate) fn one_line(e: &crate::backend::Element) -> bool {
    let role = e.role.to_lowercase();
    [
        "entry",
        "text field",
        "password",
        "search",
        "combo box",
        "spin button",
    ]
    .iter()
    .any(|r| role.contains(r))
}

pub(crate) fn has_target(args: &Value) -> bool {
    ["id", "name", "x"].iter().any(|k| args.get(*k).is_some())
}

pub(crate) fn facts(seen: &Seen, hit: &Hit) -> Facts {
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

pub(crate) async fn send(s: &Screen, act: Act) -> Result<(), String> {
    // a browser showing AnyBot's own page: its buttons answer the Bot's own questions (#538)
    if !matches!(act, Act::OpenApp { .. })
        && s.front().await.is_ok_and(|f| crate::own::anybot_page(&f))
    {
        return Err(words::OWN_WINDOW.to_owned());
    }
    s.backend.act(act).await.map_err(|e| said(&e))
}

async fn click(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<String, String> {
    let (seen, hit, _) = aim(s, ctx, args, false).await?;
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
    if args.get("secret").is_some() {
        return crate::fill::fill(s, ctx, args).await;
    }
    let typed = text(args, "text").ok_or(words::NEED_TEXT)?.to_owned();
    // a placeholder is a shell's, not a field's: typed as it is, it is a wrong password
    if typed.contains("{{secret:") {
        return Err(words::NO_PLACEHOLDER.to_owned());
    }
    if has_target(args) {
        let (seen, hit, _) = aim(s, ctx, args, false).await?;
        // a code only a person may read is never typed by the Bot (#585)
        if seen.captcha.is_some()
            && hit
                .el
                .as_ref()
                .is_some_and(|e| crate::captcha::is_code_field(&e.el))
        {
            return Err(words::CAPTCHA_NO_TYPE.to_owned());
        }
        s.ask(ctx, "operate", &facts(&seen, &hit)).await?;
        let what = hit.describe();
        let field = hit.el.as_ref().map(|e| e.el.key.clone());
        // a one-line field's old text is replaced, as a person selects it first; `append` keeps it (OLD AnyBot)
        let replace = hit.el.as_ref().is_some_and(|e| one_line(&e.el))
            && args.get("append").and_then(Value::as_bool) != Some(true);
        send(
            s,
            Act::Type {
                text: typed.clone(),
                into: hit.el.map(|e| e.el),
                replace,
            },
        )
        .await?;
        if let Some(field) = field {
            s.expect_typed(field, typed);
        }
        return Ok(words::done(&words::typed_into(&what)));
    }
    let front = in_front(s, ctx).await?;
    // typed into whatever has the focus: with a code only a person may read on the screen, that may be its field
    if s.kept().await.is_some_and(|k| crate::captcha::shown(&k)) {
        return Err(words::CAPTCHA_NO_TYPE.to_owned());
    }
    ask_front(s, ctx, &front).await?;
    send(
        s,
        Act::Type {
            text: typed,
            into: None,
            replace: false,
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

/// Where to turn the wheel when nothing is named: the middle of the window in front (its biggest element, when that
/// takes up a good part of the screen), else the middle of the screen. The middle of the screen can be the border
/// between two windows, and the wheel then goes to the wrong one (#514).
fn scroll_spot(seen: &Seen) -> (i32, i32) {
    let f = &seen.shot.frame;
    let (sw, sh) = (
        i32::try_from(f.w).unwrap_or(i32::MAX),
        i32::try_from(f.h).unwrap_or(i32::MAX),
    );
    // only the part of an element that is on the screen counts: a page's long section reaches far below it
    let visible = |r: crate::backend::Rect| {
        let (x0, y0) = (r.x.max(0), r.y.max(0));
        let (x1, y1) = ((r.x + r.w).min(sw), (r.y + r.h).min(sh));
        (x1 > x0 && y1 > y0).then_some((x0, y0, x1 - x0, y1 - y0))
    };
    let big = seen
        .view
        .0
        .iter()
        .filter_map(|e| visible(e.el.rect))
        .max_by_key(|(_, _, w, h)| i64::from(*w) * i64::from(*h))
        .filter(|(_, _, w, h)| i64::from(*w) * i64::from(*h) * 10 >= i64::from(sw) * i64::from(sh));
    big.map_or((sw / 2, sh / 2), |(x, y, w, h)| (x + w / 2, y + h / 2))
}

/// Where the wheel turns when nothing is named, from the kept look while that place looks the same (#538: a scroll
/// does not wait for the elements to be read again), else from a new look.
async fn wheel_spot(s: &Screen, ctx: &ToolContext) -> Result<(Seen, Hit), String> {
    if let Some(kept) = s.kept().await
        && let Ok(now) = s.glance().await
    {
        let seen = s.see(ctx, kept.clone()).await;
        let at = scroll_spot(&seen);
        let hit = Hit { el: None, at };
        if unchanged(&kept, &now, &hit) {
            let el = seen.view.at(at.0, at.1).cloned();
            return Ok((seen, Hit { el, at }));
        }
    }
    let seen = s.look(ctx).await?;
    let at = scroll_spot(&seen);
    let el = seen.view.at(at.0, at.1).cloned();
    Ok((seen, Hit { el, at }))
}

async fn scroll(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<String, String> {
    let (seen, hit) = if has_target(args) {
        let (seen, hit, _) = aim(s, ctx, args, false).await?;
        (seen, hit)
    } else {
        wheel_spot(s, ctx).await?
    };
    s.ask(ctx, "operate", &facts(&seen, &hit)).await?;
    let amount = int(args, "amount").unwrap_or(3).clamp(1, MAX_SCROLL);
    let up = text(args, "direction") == Some("up");
    let lines = i32::try_from(if up { -amount } else { amount }).unwrap_or(0);
    send(s, Act::Scroll { at: hit.at, lines }).await?;
    Ok(words::done(&words::scrolled(up, amount)))
}

async fn drag(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<String, String> {
    let (seen, from, to) = aim(s, ctx, args, true).await?;
    let to = to.ok_or(words::NEED_TARGET)?;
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
    let before = s.front().await.ok();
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
        // the program is in front by the name it was asked for (or the browser standing in for it), or something new came to the front (a program's own
        // name often is not what it asked for: `soffice` shows up as `libreoffice-startcenter`)
        // a browser asked for may come up as another one (the one installed here stands in for it)
        let same_kind =
            crate::native_act::is_browser(&name) && crate::native_act::is_browser(&front.program);
        if front.program.to_lowercase().contains(&name.to_lowercase())
            || same_kind
            || before.as_ref().is_some_and(|b| *b != front)
        {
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
        "hover" => crate::hold::hover(s, ctx, args).await,
        "long_press" => crate::hold::long_press(s, ctx, args).await,
        "open_app" => open_app(s, ctx, args).await,
        _ => Err(words::NO_ACTION.to_owned()),
    }
}

#[cfg(test)]
mod tests;
