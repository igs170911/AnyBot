//! The `computer` tool: one tool, the action in `args.action`.

use std::sync::Arc;

use anybot_tools::{BoxFuture, Note, PermitCheck, Tool, ToolContext, ToolOutput};
use serde_json::{Map, Value, json};

use crate::act::{step, text};
use crate::batch;
use crate::careful::Careful;
use crate::frame::smaller;
use crate::report::{elements_in, report, save_png};
use crate::screen::Screen;
use crate::wait;
use crate::words;

/// The names of the actions, in the order the model reads them.
pub const ACTIONS: &[&str] = &[
    "screenshot",
    "zoom",
    "click",
    "type",
    "key",
    "scroll",
    "drag",
    "hover",
    "long_press",
    "open_app",
    "wait",
    "menu",
    "batch",
];

/// The most a `zoom` enlarges (wiki 84).
pub const MAX_ZOOM: f64 = 4.0;

fn properties() -> Map<String, Value> {
    let fields = json!({
        "id": { "type": "integer", "description": "element number [n] from the last look" },
        "name": { "type": "string", "description": "the element's text, when there is no id" },
        "x": { "type": "integer", "description": "screenshot pixels; zoom: the region's left" },
        "y": { "type": "integer", "description": "as x; zoom: the region's top" },
        "button": { "type": "string", "enum": ["left", "right"] },
        "double": { "type": "boolean" },
        "mods": { "type": "array", "items": { "type": "string" }, "description": "click: keys held (ctrl, shift, alt)" },
        "text": { "type": "string", "description": "type: the text; wait: text to appear" },
        "key": { "type": "string", "description": "e.g. ctrl+s, Enter" },
        "ms": { "type": "integer", "description": "long_press: 200-5000 (default 600)" },
        "direction": { "type": "string", "enum": ["down", "up", "left", "right"] },
        "amount": { "type": "integer", "description": "scroll: notches 1-20 (default 3); key: times" },
        "to_id": { "type": "integer", "description": "drag: drop here (or to_name, to_x/to_y)" },
        "to_name": { "type": "string" },
        "to_x": { "type": "integer" },
        "to_y": { "type": "integer" },
        "app": { "type": "string", "description": "open_app: program or open window's title" },
        "file": { "type": "string", "description": "open_app: path or https:// address" },
        "keep": { "type": "boolean", "description": "open_app: leave it open for the user" },
        "w": { "type": "integer" },
        "h": { "type": "integer" },
        "scale": { "type": "number", "description": "zoom: times, at most 4 (default 2)" },
        "show": { "type": "boolean", "description": "screenshot: also show it to the user in the chat, as proof of a screen change you report done or when they ask to see the screen" },
        "append": { "type": "boolean", "description": "type: add, not replace" },
        "secret": { "type": "integer", "description": "type: a saved login, card or contact number (vault_list) typed into the field id/name points at instead of text, unseen by you; never write {{secret:…}} in text" },
        "field": { "type": "string", "description": "type with secret: username, password (default), otp; number, expiry, cvv, holder; name, phone, email, address" },
        "gone": { "type": "string", "description": "wait: text to disappear" },
        "timeout": { "type": "integer", "description": "wait: seconds 1-60 (default 10)" },
        "path": { "type": "array", "items": { "type": "string" }, "description": "menu: names in order" }
    });
    let mut map = fields.as_object().cloned().unwrap_or_default();
    map.insert(
        "action".to_owned(),
        json!({ "type": "string", "enum": ACTIONS }),
    );
    map
}

/// What a `batch` step may do: the actions and fields of a call of its own,
/// less those a batch refuses, with no help (it is said once, above them), and what must show after it.
fn batch_step(props: &Map<String, Value>) -> Value {
    const NOT_IN_BATCH: &[&str] = &["screenshot", "zoom", "open_app", "wait", "menu", "batch"];
    const FIELDS_NOT: &[&str] = &[
        "app", "file", "keep", "w", "h", "scale", "gone", "timeout", "mods", "button", "double",
        "to_name", "to_x", "to_y", "secret", "field", "path", "show",
    ];
    let mut step: Map<String, Value> = props
        .iter()
        .filter(|(k, _)| !FIELDS_NOT.contains(&k.as_str()))
        .map(|(k, v)| {
            let mut v = v.clone();
            if let Some(o) = v.as_object_mut() {
                o.remove("description");
            }
            (k.clone(), v)
        })
        .collect();
    let actions: Vec<&str> = ACTIONS
        .iter()
        .copied()
        .filter(|a| !NOT_IN_BATCH.contains(a))
        .collect();
    step.insert(
        "action".to_owned(),
        json!({ "type": "string", "enum": actions }),
    );
    step.insert(
        "expect".to_owned(),
        json!({ "type": "string", "description": "text on the screen after it" }),
    );
    json!({ "type": "object", "properties": Value::Object(step), "required": ["action"] })
}

/// `args` made to fit the schema, the way a call is taken before it runs.
pub(crate) fn fit(args: Value) -> Result<Value, String> {
    anybot_tools::coerce_args(&schema(), args)
}

/// The model's schema of the arguments.
pub fn schema() -> Value {
    let mut props = properties();
    let step = batch_step(&props);
    props.insert(
        "steps".to_owned(),
        json!({ "type": "array", "items": step, "description": "batch: each like a call of its own" }),
    );
    props.insert(
        "machine".to_owned(),
        json!({ "type": "string", "description": "whose screen: name, alias or host (default: where this conversation works)" }),
    );
    json!({ "type": "object", "properties": Value::Object(props), "required": ["action"] })
}

const NOTES: &[Note] = &[
    Note::plain(words::NOTE_ORDER),
    Note::plain(words::NOTE_KEYS),
    Note::plain(words::NOTE_BATCH),
    Note::plain(words::NOTE_ZOOM),
    Note::plain(words::NOTE_OPEN),
    Note::plain(words::NOTE_HANDOFF),
];

/// Only look: the picture and the numbered elements.
async fn screenshot(s: &Screen, ctx: &ToolContext, shown: bool) -> Result<ToolOutput, String> {
    s.ask_look(ctx).await?;
    let seen = s.look(ctx).await?;
    let sent = crate::posting::seen_later(s, ctx, &seen).await;
    let lines: Vec<String> = sent.into_iter().collect();
    Ok(report(s, ctx, &seen, &lines, false, s.backend.cursor(), shown).await)
}

/// A region of the screen, enlarged to read small text.
async fn zoom(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<ToolOutput, String> {
    let n = |k: &str| args.get(k).and_then(Value::as_i64);
    let (Some(x), Some(y)) = (n("x"), n("y")) else {
        return Err(words::NEED_REGION.to_owned());
    };
    let w = n("w").unwrap_or(320);
    let h = n("h").unwrap_or(240);
    s.ask_look(ctx).await?;
    let seen = s.look(ctx).await?;
    let scale = s.shown_scale(ctx.bot_id).unwrap_or(seen.scale);
    let at = |v: i64| (v as f64 * scale).round() as i32;
    let region = crate::backend::Rect {
        x: at(x),
        y: at(y),
        w: at(w),
        h: at(h),
    };
    let crop = seen.shot.frame.crop(region).ok_or(words::REGION_EMPTY)?;
    let times = args
        .get("scale")
        .and_then(Value::as_f64)
        .unwrap_or(2.0)
        .clamp(1.0, MAX_ZOOM);
    let mut big = crop.resized(
        (f64::from(crop.w) * times) as u32,
        (f64::from(crop.h) * times) as u32,
    );
    crate::overlay::draw_zoom_ruler(&mut big, x, y, times * scale);
    let (bytes, ext) = smaller(&big, big.to_png());
    let detail = save_png(ctx, &bytes, ext, "zoom", false).await?;
    // a model that cannot see the enlarged picture still gets what is in that region, as words
    let said = format!(
        "{}\n{}",
        words::zoomed(x, y, w, h, times),
        elements_in(&seen, (x, y, w, h))
    );
    Ok(ToolOutput::ok(said).with_detail(detail))
}

/// Whether the arguments (or a batch's steps) name an element by a number.
pub(crate) fn names_a_number(args: &Value) -> bool {
    let own = ["id", "to_id"].iter().any(|k| args.get(*k).is_some());
    let steps = args
        .get("steps")
        .and_then(Value::as_array)
        .is_some_and(|l| l.iter().any(names_a_number));
    own || steps
}

async fn dispatch(s: &Screen, args: &Value, ctx: &ToolContext) -> Result<ToolOutput, String> {
    s.clock_begin();
    let mut out = dispatch_timed(s, args, ctx).await;
    s.clock_end();
    if let Ok(out) = &mut out {
        crate::blind::tell_once(s, ctx, out).await;
    }
    out
}

async fn dispatch_timed(s: &Screen, args: &Value, ctx: &ToolContext) -> Result<ToolOutput, String> {
    s.ready().await?;
    let action = text(args, "action").ok_or(words::NO_ACTION)?;
    // a number before any look is a guess: nothing is done, and the look the Bot needs comes back at once (#585)
    if !matches!(action, "screenshot" | "zoom")
        && names_a_number(args)
        && s.last_front(ctx.bot_id).is_none()
    {
        let mut out = screenshot(s, ctx, false).await?;
        out.text = format!("{}\n{}", words::NO_LOOK_SHOWN, out.text);
        out.is_error = true;
        return Ok(out);
    }
    match action {
        "screenshot" => {
            let show = args.get("show").and_then(Value::as_bool) == Some(true);
            screenshot(s, ctx, show).await
        }
        "zoom" => zoom(s, ctx, args).await,
        "batch" => {
            let _hands = s.pages().hands.lock().await;
            batch::run(s, ctx, args).await
        }
        "wait" => wait::run(s, ctx, args).await,
        // an action answers with what changed and its numbers, and the picture after it for a model that sees (#697)
        _ => {
            let hint = s.make_way().await?;
            let _hands = s.pages().hands.lock().await;
            let what = step(s, ctx, action, args)
                .await
                .map_err(|why| words::told(hint, &why))?;
            let what = words::told(hint, &what);
            let (o, seen) = s.after(ctx, what, args).await?;
            let _lap = s.lap(crate::clock::Phase::Reply);
            Ok(crate::observe::answer(s, ctx, o, &seen).await)
        }
    }
}

struct ComputerTool {
    screen: Screen,
}

impl Tool for ComputerTool {
    fn name(&self) -> &str {
        "computer"
    }
    fn description(&self) -> &str {
        words::DESC
    }
    fn notes(&self) -> &[Note] {
        NOTES
    }
    fn schema(&self) -> Value {
        schema()
    }
    fn one_at_a_time(&self) -> bool {
        true
    }
    /// A batch can start while the model is still writing its steps: they come one by one in `ctx.more`.
    fn items_field(&self, args: &Value) -> Option<&'static str> {
        (text(args, "action") == Some("batch")).then_some("steps")
    }
    fn category(&self) -> Option<&str> {
        Some("screen")
    }
    fn turn_ended(&self, _bot: i64, thread: i64, turn: i64) -> BoxFuture<'_, ()> {
        Box::pin(self.screen.end_turn(thread, turn))
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        let args = crate::act::keys_named_as_text(args);
        Box::pin(async move {
            match dispatch(&self.screen, &args, &ctx).await {
                Ok(out) => out,
                Err(why) => ToolOutput::error(why),
            }
        })
    }
}

impl Screen {
    /// The `computer` tool, behind the permit check.
    pub fn tools(&self, check: &Arc<dyn PermitCheck>) -> Vec<Arc<dyn Tool>> {
        let tool: Arc<dyn Tool> = Arc::new(ComputerTool {
            screen: self.clone(),
        });
        let careful = |tool| -> Arc<dyn Tool> {
            Arc::new(Careful {
                tool,
                screen: self.clone(),
            })
        };
        let tools = anybot_tools::guarded(vec![tool], check);
        tools.into_iter().map(careful).collect()
    }
}
