//! The actions that do something to the screen, one function each. Every one
//! looks first, tells the permission gate what it is about to do to which
//! program and which text (FR-scr-10), and only then sends it to the backend.
//! A point is judged by the element that is there now, not by an old look
//! (FR-scr-12).

use anybot_tools::ToolContext;
use serde_json::Value;

use crate::backend::{Act, App};
use crate::clock::Phase;

use self::reach::Reach;
pub(crate) use self::switch::raise;
pub(crate) use self::target::{Hit, aim, facts, has_caret, has_target, one_line, unchanged};
use crate::posting::whole::Way;
use crate::screen::{Facts, Screen, Seen, said};
use crate::words;

/// Longest scroll in one action (FR-scr, wiki 84: 1 to 20 notches).
const MAX_SCROLL: i64 = 20;

pub(crate) fn int(args: &Value, key: &str) -> Option<i64> {
    args.get(key).and_then(Value::as_i64)
}

pub(crate) fn text<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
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
    let _lap = s.lap(Phase::Send);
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
    crate::blind::refuse(s, ctx, &seen, Way::Press).await?;
    crate::posting::before(s, ctx, &seen, crate::posting::clicks_send(&hit)).await?;
    let what = hit.describe();
    let el = hit.el.as_ref().map(|e| &e.el);
    s.posting().whole.clicked(ctx.bot_id, el, double);
    if let Err(why) = send(
        s,
        Act::Click {
            at: hit.at,
            element: hit.el.map(|e| e.el),
            right,
            double,
            mods,
        },
    )
    .await
    {
        s.posting().cancel(ctx.bot_id);
        return Err(why);
    }
    s.note_click(ctx.bot_id, hit.at);
    Ok(words::done(&words::clicked(&what, right, double)))
}

/// `type`'s field named the way `drag` names where it ends (`to_id`, `to_name`, `to_x`/`to_y`: Grok wrote `to_id`
/// for the rename box and the words went in after the selected name, `b.txt.txt`): the field it means.
fn field_named_as_drop(args: &Value) -> Option<Value> {
    if has_target(args) {
        return None;
    }
    let mut out = args.clone();
    let map = out.as_object_mut()?;
    let mut moved = false;
    for k in ["id", "name", "x", "y"] {
        if let Some(v) = map.remove(&format!("to_{k}")) {
            map.insert(k.to_owned(), v);
            moved = true;
        }
    }
    moved.then_some(out)
}

/// `key`'s keys written as `text`, as `type` has them (`{"action": "key", "text": "ctrl+l"}`: 12-30 it was refused, and
/// the address typed next went into a reply box and was posted; 12-31 it stopped a run): the call it means. So for the
/// steps of a batch.
pub(crate) fn keys_named_as_text(mut args: Value) -> Value {
    if let Some(steps) = args.get_mut("steps").and_then(Value::as_array_mut) {
        for one in steps {
            *one = keys_named_as_text(one.take());
        }
    }
    let of_key = text(&args, "action") == Some("key") && text(&args, "key").is_none();
    let keys = text(&args, "text").filter(|t| of_key && crate::keys::parse_combo(t).is_some());
    if let Some(keys) = keys.map(|k| Value::from(k.trim()))
        && let Some(map) = args.as_object_mut()
    {
        map.remove("text");
        map.insert("key".to_owned(), keys);
    }
    args
}

/// Whether a transient popup (such as a browser Autofill dropdown or popup menu) covers `hit.at`,
/// so clicking `hit.at` would dismiss the popup instead of focusing the target field.
pub(crate) fn popup_covering(seen: &Seen, hit: &Hit) -> bool {
    let target_key = hit.el.as_ref().map(|e| e.el.key.as_str());
    seen.shot.elements.iter().any(|e| {
        if target_key == Some(e.key.as_str()) || !e.rect.contains(hit.at.0, hit.at.1) {
            return false;
        }
        let role = e.role.to_ascii_lowercase();
        let name = e.name.to_ascii_lowercase();
        name == "autofill"
            || name.contains("autocomplete")
            || role.contains("popup")
            || role == "menu"
            || role == "menu item"
            || role == "list box"
    })
}

async fn type_text(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<String, String> {
    let fixed = field_named_as_drop(args);
    let args = fixed.as_ref().unwrap_or(args);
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
        if let Some(way) = Way::of_text(&typed) {
            crate::blind::refuse(s, ctx, &seen, way).await?;
        }
        if popup_covering(&seen, &hit) {
            let _ = send(
                s,
                Act::Key {
                    combo: "Escape".to_owned(),
                },
            )
            .await;
            tokio::time::sleep(std::time::Duration::from_millis(60)).await;
        }
        let what = hit.describe();
        let field = hit.el.as_ref().map(|e| e.el.key.clone());
        // a one-line field's old text is replaced, as a person selects it first; `append` keeps it (OLD AnyBot)
        let replace = hit.el.as_ref().is_some_and(|e| one_line(&e.el))
            && args.get("append").and_then(Value::as_bool) != Some(true);
        let into = hit.el.as_ref().map(|e| &e.el);
        let draft = s.posting().whole.put(ctx.bot_id, &typed, into, replace);
        send(
            s,
            Act::Type {
                text: typed.clone(),
                into: hit.el.map(|e| e.el),
                replace,
            },
        )
        .await?;
        s.note_click(ctx.bot_id, hit.at);
        s.posting().draft(ctx.bot_id, &typed, draft);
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
    if let Some(way) = Way::of_text(&typed) {
        let seen = s.look(ctx).await?;
        crate::blind::refuse(s, ctx, &seen, way).await?;
    }
    let draft = s.posting().whole.put(ctx.bot_id, &typed, None, false);
    send(
        s,
        Act::Type {
            text: typed.clone(),
            into: None,
            replace: false,
        },
    )
    .await?;
    s.posting().draft(ctx.bot_id, &typed, draft);
    Ok(words::done(&words::typed_front(&front.program)))
}

async fn key(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<String, String> {
    let combo = text(args, "key").ok_or(words::NEED_KEY)?.to_owned();
    if crate::keys::parse_combo(&combo).is_none() {
        return Err(words::unknown_key(&combo));
    }
    let front = in_front(s, ctx).await?;
    ask_front(s, ctx, &front).await?;
    let sends = crate::posting::send_key(&combo);
    let way = Way::of_key(&combo).filter(|w| s.posting().whole.may_send(ctx.bot_id, *w));
    if sends || way.is_some() {
        let seen = s.look(ctx).await?;
        if let Some(way) = way {
            crate::blind::refuse(s, ctx, &seen, way).await?;
        }
        crate::posting::before(s, ctx, &seen, sends).await?;
    }
    if crate::posting::whole::paste_key(&combo) {
        // a line end that is pasted enters nothing
        let pasted = s.backend.copied().await.unwrap_or_default();
        let pasted = pasted.trim_end_matches(['\n', '\r']);
        s.posting().whole.put(ctx.bot_id, pasted, None, false);
    } else {
        s.posting().whole.pressed(ctx.bot_id, &combo);
    }
    if crate::typed::submits(&combo) {
        s.forget_typed();
    }
    // a key that may send is pressed once, whatever is asked
    let times = if sends {
        1
    } else {
        int(args, "amount").unwrap_or(1).clamp(1, MAX_SCROLL)
    };
    for _ in 0..times {
        let one = Act::Key {
            combo: combo.clone(),
        };
        if let Err(why) = send(s, one).await {
            s.posting().cancel(ctx.bot_id);
            return Err(why);
        }
    }
    Ok(words::done(&words::pressed(&combo, &front.program, times)))
}

/// Where to turn the wheel when nothing is named: the middle of the window in front (its biggest element, when that
/// takes up a good part of the screen), else the middle of the screen. The middle of the screen can be the border
/// between two windows, and the wheel then goes to the wrong one (#514). With `window` (where the window in front is)
/// only what lies in it counts: a bigger window of the same program behind it, showing beside it, is not the one that
/// was asked (M6-polish.2: the wheel turned a person's own page).
pub(crate) fn scroll_spot(seen: &Seen, window: Option<crate::backend::Rect>) -> (i32, i32) {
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
    let in_window = |&(x, y, w, h): &(i32, i32, i32, i32)| {
        window.is_none_or(|win| win.contains(x + w / 2, y + h / 2))
    };
    let big = seen
        .view
        .0
        .iter()
        .filter_map(|e| visible(e.el.rect))
        .filter(in_window)
        .max_by_key(|(_, _, w, h)| i64::from(*w) * i64::from(*h))
        .filter(|(_, _, w, h)| i64::from(*w) * i64::from(*h) * 10 >= i64::from(sw) * i64::from(sh));
    let middle = window
        .and_then(|w| visible(w).map(|(x, y, w, h)| (x + w / 2, y + h / 2)))
        .unwrap_or((sw / 2, sh / 2));
    big.map_or(middle, |(x, y, w, h)| (x + w / 2, y + h / 2))
}

/// Where the wheel turns when nothing is named, from the kept look while that place looks the same (#538: a scroll
/// does not wait for the elements to be read again), else from a new look.
async fn wheel_spot(s: &Screen, ctx: &ToolContext) -> Result<(Seen, Hit), String> {
    if let Some(kept) = s.kept().await
        && let Ok(now) = s.glance().await
    {
        let seen = s.see(ctx, kept.clone()).await;
        let at = scroll_spot(&seen, s.backend.front_rect(&seen.shot.front).await);
        let hit = Hit {
            el: None,
            at,
            shown: at,
        };
        if unchanged(&kept, &now, &hit) {
            let el = seen.view.at(at.0, at.1).cloned();
            return Ok((seen, Hit { el, at, shown: at }));
        }
    }
    let seen = s.look(ctx).await?;
    let at = scroll_spot(&seen, s.backend.front_rect(&seen.shot.front).await);
    let el = seen.view.at(at.0, at.1).cloned();
    Ok((seen, Hit { el, at, shown: at }))
}

async fn scroll(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<String, String> {
    // a name scrolled out of sight says how far to go: there, and no further
    if let Some(name) = text(args, "name").filter(|_| args.get("id").is_none())
        && let Reach::There = reach::reach(s, ctx, name).await?
    {
        return Ok(words::done(&words::scrolled_to(name)));
    }
    let (seen, hit) = if has_target(args) {
        let (seen, hit, _) = aim(s, ctx, args, false).await?;
        (seen, hit)
    } else {
        wheel_spot(s, ctx).await?
    };
    s.ask(ctx, "operate", &facts(&seen, &hit)).await?;
    let amount = int(args, "amount").unwrap_or(3).clamp(1, MAX_SCROLL);
    let dir = text(args, "direction").unwrap_or("down");
    let act = match dir {
        "up" => Act::Scroll {
            at: hit.at,
            lines: i32::try_from(-amount).unwrap_or(0),
        },
        "left" => Act::ScrollHorizontal {
            at: hit.at,
            lines: i32::try_from(-amount).unwrap_or(0),
        },
        "right" => Act::ScrollHorizontal {
            at: hit.at,
            lines: i32::try_from(amount).unwrap_or(0),
        },
        _ => Act::Scroll {
            at: hit.at,
            lines: i32::try_from(amount).unwrap_or(0),
        },
    };
    send(s, act).await?;
    Ok(words::done(&words::scrolled(dir, amount)))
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
    s.note_click(ctx.bot_id, to.at);
    Ok(words::done(&what))
}

/// Do one action named by `action` with `args`, and say what was done.
pub(crate) async fn step(
    s: &Screen,
    ctx: &ToolContext,
    action: &str,
    args: &Value,
) -> Result<String, String> {
    s.failures().check(ctx.bot_id, action, args)?;
    s.repeat_refused(ctx.bot_id, args).await?;
    let _lap = s.lap(Phase::Look);
    let done = match action {
        "click" => click(s, ctx, args).await,
        "type" => type_text(s, ctx, args).await,
        "key" => key(s, ctx, args).await,
        "scroll" => scroll(s, ctx, args).await,
        "drag" => drag(s, ctx, args).await,
        "hover" => crate::hold::hover(s, ctx, args).await,
        "long_press" => crate::hold::long_press(s, ctx, args).await,
        "open_app" => open::open_app(s, ctx, args).await,
        "menu" => crate::menu::run(s, ctx, args).await,
        _ => Err(words::NO_ACTION.to_owned()),
    };
    if done.is_ok() {
        s.failures().mend(ctx.bot_id);
    }
    done
}

mod open;
mod reach;
mod switch;
mod target;
#[cfg(test)]
mod tests;
