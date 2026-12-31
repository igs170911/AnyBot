//! Pointing without clicking: resting the pointer on an element (a menu that opens
//! on hover, a tooltip) and holding a button down for a while (a long press). Both
//! are the pointer moves and presses the live view's hand already sends.

use std::time::Duration;

use anybot_tools::ToolContext;
use serde_json::Value;

use crate::act::{aim, facts, int, send, text};
use crate::backend::Act;
use crate::input::Button;
use crate::posting::whole::Way;
use crate::screen::Screen;
use crate::words;

/// Default, shortest and longest hold of a `long_press`, in milliseconds.
const HOLD: (i64, i64, i64) = (600, 200, 5000);

/// Rest the pointer on an element so its menu or tooltip shows.
pub(crate) async fn hover(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<String, String> {
    let (seen, hit, _) = aim(s, ctx, args, false).await?;
    s.ask(ctx, "operate", &facts(&seen, &hit)).await?;
    s.note_click(ctx.bot_id, hit.at);
    send(s, Act::Move { at: hit.at }).await?;
    Ok(words::done(&words::hovered(&hit.describe())))
}

/// Press a button on an element, hold it for `ms` milliseconds, then let go.
pub(crate) async fn long_press(
    s: &Screen,
    ctx: &ToolContext,
    args: &Value,
) -> Result<String, String> {
    let (seen, hit, _) = aim(s, ctx, args, false).await?;
    s.ask(ctx, "operate", &facts(&seen, &hit)).await?;
    // let go, it is a click
    crate::blind::refuse(s, ctx, &seen, Way::Press).await?;
    s.note_click(ctx.bot_id, hit.at);
    let ms = int(args, "ms").unwrap_or(HOLD.0).clamp(HOLD.1, HOLD.2);
    let button = Button::named(text(args, "button"));
    let press = |down| Act::Press {
        at: hit.at,
        button,
        down,
        mods: Vec::new(),
    };
    send(s, press(true)).await?;
    // the wait and the letting go run on their own: a stop during the hold
    // still lets go, so no button stays down
    let backend = s.backend.clone();
    let up = press(false);
    let hold = Duration::from_millis(ms.unsigned_abs());
    let release = tokio::spawn(async move {
        tokio::time::sleep(hold).await;
        backend.act(up).await
    });
    match release.await {
        Ok(r) => r.map_err(|e| crate::screen::said(&e))?,
        Err(e) => return Err(e.to_string()),
    }
    Ok(words::done(&words::held(&hit.describe(), ms)))
}
