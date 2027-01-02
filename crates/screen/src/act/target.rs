//! Where an action lands: the element or point the arguments name, judged by
//! what is there now, and the words the permission gate is told about it.

use anybot_tools::ToolContext;
use serde_json::Value;

use super::{int, text};
use crate::screen::{Facts, Screen, Seen};
use crate::table::Numbered;
use crate::words;

/// Where an action lands: the element there, the point in screen pixels (`at`), and the point in screenshot pixels (`shown`).
pub(crate) struct Hit {
    pub el: Option<Numbered>,
    pub at: (i32, i32),
    pub shown: (i32, i32),
}

impl Hit {
    pub(crate) fn describe(&self) -> String {
        match &self.el {
            Some(e) if !e.el.name.is_empty() => format!("「{}」[{}]", e.el.name, e.n),
            Some(e) if crate::table::listed(&e.el) => format!("[{}]", e.n),
            _ => format!("({}, {})", self.shown.0, self.shown.1),
        }
    }
}

fn native(scale: f64, v: i64) -> i32 {
    (v as f64 * scale).round() as i32
}

fn from_native(scale: f64, p: (i32, i32)) -> (i32, i32) {
    let s = if scale > 0.0 { scale } else { 1.0 };
    (
        (p.0 as f64 / s).round() as i32,
        (p.1 as f64 / s).round() as i32,
    )
}

/// The element or point the arguments name, with `prefix` (`` or `to_`) in front of `id`, `name`, `x`, `y`.
pub(crate) fn pick(seen: &Seen, scale: f64, args: &Value, prefix: &str) -> Result<Hit, String> {
    let key = |k: &str| format!("{prefix}{k}");
    if let Some(n) = int(args, &key("id")) {
        let found = u32::try_from(n).ok().and_then(|n| seen.view.by_number(n));
        let e = found.ok_or_else(|| words::no_such_number(u32::try_from(n).unwrap_or(0)))?;
        let at = e.el.rect.center();
        return Ok(Hit {
            at,
            shown: from_native(scale, at),
            el: Some(e.clone()),
        });
    }
    let has_point = int(args, &key("x")).is_some() && int(args, &key("y")).is_some();
    if let Some(name) = text(args, &key("name")) {
        let found = seen.view.by_name(name);
        match found.as_slice() {
            [one] => {
                let at = one.el.rect.center();
                return Ok(Hit {
                    at,
                    shown: from_native(scale, at),
                    el: Some((*one).clone()),
                });
            }
            [] if !has_point => {
                let shown: Vec<String> = seen
                    .view
                    .0
                    .iter()
                    .filter(|e| !e.el.name.is_empty() && crate::table::listed(&e.el))
                    .take(8)
                    .map(|e| format!("[{}]{}", e.n, e.el.name))
                    .collect();
                return Err(words::no_such_name(name, &shown));
            }
            many if !has_point => {
                let names: Vec<String> = many
                    .iter()
                    .map(|e| format!("[{}]{}", e.n, e.el.name))
                    .collect();
                return Err(words::many_names(name, &names));
            }
            // caller also gave (x, y): use the coordinates when the name is missing or ambiguous
            _ => {}
        }
    }
    match (int(args, &key("x")), int(args, &key("y"))) {
        (Some(x), Some(y)) => {
            let at = (native(scale, x), native(scale, y));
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
                shown: (i32::try_from(x).unwrap_or(0), i32::try_from(y).unwrap_or(0)),
            })
        }
        _ => Err(words::NEED_TARGET.to_owned()),
    }
}

/// Where an action points is still what the kept look saw there when the pixels of that place are (nearly) the same now:
/// the element's own box, or a small square around a bare point (#538: one element is checked, not the whole window).
pub(crate) fn unchanged(kept: &crate::backend::Shot, now: &crate::frame::Frame, hit: &Hit) -> bool {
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
    let bot_scale = s.shown_scale(ctx.bot_id);
    let both = |seen: &Seen| -> Result<(Hit, Option<Hit>), String> {
        let scale = bot_scale.unwrap_or(seen.scale);
        let hit = pick(seen, scale, args, "")?;
        let to = if two {
            Some(pick(seen, scale, args, "to_")?)
        } else {
            None
        };
        Ok((hit, to))
    };
    // a bare point is held to the picture the Bot chose it from (M6-polish.3a)
    let given = crate::spot::names_a_point(args)
        .then(|| s.given(ctx.bot_id))
        .flatten();
    let spot_ok = |hit: &Hit, now: &crate::frame::Frame| {
        given
            .as_ref()
            .is_none_or(|g| !crate::spot::changed(g, now, hit.at))
    };
    if let Some(kept) = s.kept().await
        && let Ok(now) = s.glance().await
    {
        let seen = s.see(ctx, kept.clone()).await;
        if let Ok((hit, to)) = both(&seen)
            && unchanged(&kept, &now, &hit)
            && to.as_ref().is_none_or(|t| unchanged(&kept, &now, t))
            && spot_ok(&hit, &now)
        {
            return Ok((seen, hit, to));
        }
    }
    let before = s.numbers(ctx.bot_id);
    let seen = s.look_again(ctx).await?;
    crate::stale::check(&before, &seen, args)?;
    let (seen, (hit, to)) = match found(s, ctx, seen, args, two, &both).await {
        Ok(f) => f,
        Err(why) => {
            scrolled_to(s, ctx, args, two, why).await?;
            let seen = s.look_again(ctx).await?;
            found(s, ctx, seen, args, two, &both).await?
        }
    };
    if !spot_ok(&hit, &seen.shot.frame) {
        let shown = hit.shown;
        let why = crate::post_words::stale_spot(i64::from(shown.0), i64::from(shown.1));
        return Err(format!("{why}\n{}", crate::report::element_lines(&seen)));
    }
    Ok((seen, hit, to))
}

type Points = (Hit, Option<Hit>);

/// Where the arguments point in `seen`, or in it with what a deeper look finds by their names.
async fn found(
    s: &Screen,
    ctx: &ToolContext,
    seen: Seen,
    args: &Value,
    two: bool,
    both: &(impl Fn(&Seen) -> Result<Points, String> + Sync),
) -> Result<(Seen, Points), String> {
    match both(&seen) {
        Ok(points) => Ok((seen, points)),
        Err(why) => {
            let seen = deeper(s, ctx, seen, args, two).await.ok_or(why)?;
            let points = both(&seen)?;
            Ok((seen, points))
        }
    }
}

/// The element named is not on the screen (`why`): when it is scrolled out of sight the page is scrolled to it.
async fn scrolled_to(
    s: &Screen,
    ctx: &ToolContext,
    args: &Value,
    two: bool,
    why: String,
) -> Result<(), String> {
    let name = text(args, "name").filter(|_| !two && args.get("id").is_none());
    let Some(name) = name else { return Err(why) };
    match super::reach::reach(s, ctx, name).await? {
        super::Reach::There => Ok(()),
        super::Reach::Stuck(below) => Err(words::out_of_sight(name, below)),
        super::Reach::No => Err(why),
    }
}

/// The look with the elements a name the arguments give is found as through the window's whole tree, put first so they
/// are numbered: a look reads only the start of a big page's tree (12-12 Gmail: the composer's 「Send」, plain on the
/// screen, was "not on the screen", and the model stopped to ask the person). `None` when nothing more is found.
async fn deeper(
    s: &Screen,
    ctx: &ToolContext,
    seen: Seen,
    args: &Value,
    two: bool,
) -> Option<Seen> {
    let keys: &[&str] = if two { &["name", "to_name"] } else { &["name"] };
    let mut found = Vec::new();
    for key in keys {
        if let Some(name) = text(args, key)
            && seen.view.by_name(name).is_empty()
        {
            found.extend(s.backend.find(name).await);
        }
    }
    let mut shot = seen.shot;
    found.retain(|e| !shot.elements.iter().any(|o| o.key == e.key));
    if found.is_empty() {
        return None;
    }
    found.append(&mut shot.elements);
    shot.elements = found;
    Some(s.see(ctx, shot).await)
}

/// Whether `e` is a field whose whole text `type` replaces, as a person selects it all first (#699: the file manager's
/// rename box is a `text box`, and typing into it added to the part it had selected, `b.txt.txt`); not a document, a
/// paragraph or a terminal, where select-all takes the whole thing.
pub(crate) fn one_line(e: &crate::backend::Element) -> bool {
    let role = e.role.to_lowercase();
    let field = [
        "entry",
        "text field",
        "text box",
        "textbox",
        "password",
        "search",
        "combo box",
        "spin button",
        "edit",
    ]
    .iter()
    .any(|r| role.contains(r))
        || role == "text";
    let whole = ["document", "paragraph", "terminal"]
        .iter()
        .any(|r| role.contains(r));
    field && !whole
}

/// Whether `e` holds words with a caret among them: a click on it puts the caret where the click lands, which is in the
/// middle of what it holds. Not a document or a terminal, where the end is somewhere else or nowhere.
pub(crate) fn has_caret(e: &crate::backend::Element) -> bool {
    let role = e.role.to_lowercase();
    one_line(e) || role.contains("text area") || role.contains("textarea")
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
