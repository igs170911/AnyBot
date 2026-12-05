//! The `computer` tool: one tool, the action in `args.action`.

use std::sync::Arc;

use anybot_tools::{BoxFuture, Note, PermitCheck, Tool, ToolContext, ToolOutput};
use serde_json::{Map, Value, json};

use crate::act::{step, text};
use crate::batch;
use crate::frame::smaller;
use crate::report::{elements_in, report, save_png};
use crate::screen::{Facts, Screen};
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
    "open_app",
    "wait",
    "batch",
];

/// The most a `zoom` enlarges (wiki 84).
pub const MAX_ZOOM: f64 = 4.0;

fn properties() -> Map<String, Value> {
    let fields = json!({
        "id": { "type": "integer", "description": "the number [n] of the element from the last screenshot" },
        "name": { "type": "string", "description": "the text on the element, when there is no id" },
        "x": { "type": "integer", "description": "a point on the screenshot (the last resort); zoom: the left edge of the region" },
        "y": { "type": "integer", "description": "a point on the screenshot (the last resort); zoom: the top edge of the region" },
        "button": { "type": "string", "enum": ["left", "right"], "description": "click" },
        "double": { "type": "boolean", "description": "click: twice" },
        "mods": { "type": "array", "items": { "type": "string" }, "description": "click: keys held down (ctrl, shift, alt)" },
        "text": { "type": "string", "description": "type: what to type; with id or name the field is clicked first and what it held is replaced; wait: text to wait for" },
        "key": { "type": "string", "description": "key: a combination such as ctrl+s or Enter" },
        "direction": { "type": "string", "enum": ["down", "up"], "description": "scroll" },
        "amount": { "type": "integer", "description": "scroll: notches, 1 to 20 (default 3)" },
        "to_id": { "type": "integer", "description": "drag: the element to drop on" },
        "to_name": { "type": "string", "description": "drag: the text of the element to drop on" },
        "to_x": { "type": "integer", "description": "drag: the point to drop on" },
        "to_y": { "type": "integer", "description": "drag: the point to drop on" },
        "app": { "type": "string", "description": "open_app: the name of the program" },
        "file": { "type": "string", "description": "open_app: a file for the program to open (a path; ~ and relative paths work)" },
        "w": { "type": "integer", "description": "zoom: width of the region" },
        "h": { "type": "integer", "description": "zoom: height of the region" },
        "scale": { "type": "number", "description": "zoom: how many times larger (at most 4, default 2)" },
        "expect": { "type": "string", "description": "batch step: text that should be on the screen after it" },
        "append": { "type": "boolean", "description": "type: add to what the field holds instead of replacing it" },
        "gone": { "type": "string", "description": "wait: text to wait to disappear" },
        "timeout": { "type": "integer", "description": "wait: seconds, 1 to 60 (default 10)" }
    });
    let mut map = fields.as_object().cloned().unwrap_or_default();
    map.insert(
        "action".to_owned(),
        json!({ "type": "string", "enum": ACTIONS }),
    );
    map
}

/// The model's schema of the arguments.
pub fn schema() -> Value {
    let mut props = properties();
    let step = json!({ "type": "object", "properties": Value::Object(props.clone()), "required": ["action"] });
    props.insert(
        "steps".to_owned(),
        json!({ "type": "array", "items": step, "description": "batch: 2 to 16 steps, each like a call of its own (no open_app, no switching programs)" }),
    );
    props.insert(
        "machine".to_owned(),
        json!({ "type": "string", "description": "the machine whose screen to use: its name or alias, or host for the one AnyBot runs on (default: where this conversation works now)" }),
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
async fn screenshot(s: &Screen, ctx: &ToolContext) -> Result<ToolOutput, String> {
    let front = s.front().await?;
    let f = Facts {
        app: front.program,
        title: front.title,
        text: String::new(),
    };
    s.ask(ctx, "look", &f).await?;
    let seen = s.look(ctx).await?;
    Ok(report(ctx, &seen, &[], false).await)
}

/// A region of the screen, enlarged to read small text.
async fn zoom(s: &Screen, ctx: &ToolContext, args: &Value) -> Result<ToolOutput, String> {
    let n = |k: &str| args.get(k).and_then(Value::as_i64);
    let (Some(x), Some(y), Some(w), Some(h)) = (n("x"), n("y"), n("w"), n("h")) else {
        return Err(words::NEED_REGION.to_owned());
    };
    let front = s.front().await?;
    let f = Facts {
        app: front.program,
        title: front.title,
        text: String::new(),
    };
    s.ask(ctx, "look", &f).await?;
    let seen = s.look(ctx).await?;
    let at = |v: i64| (v as f64 * seen.scale).round() as i32;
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
    let big = crop.resized(
        (f64::from(crop.w) * times) as u32,
        (f64::from(crop.h) * times) as u32,
    );
    let (bytes, ext) = smaller(&big, big.to_png());
    let detail = save_png(ctx, &bytes, ext, "zoom").await?;
    // a model that cannot see the enlarged picture still gets what is in that region, as words
    let said = format!(
        "{}\n{}",
        words::zoomed(x, y, w, h, times),
        elements_in(&seen, (x, y, w, h))
    );
    Ok(ToolOutput::ok(said).with_detail(detail))
}

/// Whether the arguments (or a batch's steps) name an element by a number.
fn names_a_number(args: &Value) -> bool {
    let own = ["id", "to_id"].iter().any(|k| args.get(*k).is_some());
    let steps = args
        .get("steps")
        .and_then(Value::as_array)
        .is_some_and(|l| l.iter().any(names_a_number));
    own || steps
}

async fn dispatch(s: &Screen, args: &Value, ctx: &ToolContext) -> Result<ToolOutput, String> {
    s.ready().await?;
    let action = text(args, "action").ok_or(words::NO_ACTION)?;
    // a number before any look is a guess: nothing is done, and the look the Bot needs comes back at once (#585)
    if !matches!(action, "screenshot" | "zoom")
        && names_a_number(args)
        && s.last_front(ctx.bot_id).is_none()
    {
        let mut out = screenshot(s, ctx).await?;
        out.text = format!("{}\n{}", words::NO_LOOK_SHOWN, out.text);
        out.is_error = true;
        return Ok(out);
    }
    match action {
        "screenshot" => screenshot(s, ctx).await,
        "zoom" => zoom(s, ctx, args).await,
        "batch" => batch::run(s, ctx, args).await,
        "wait" => wait::run(s, ctx, args).await,
        // an action answers in words, with what changed and its numbers; a picture only with `screenshot` (#538, #585)
        _ => {
            let what = step(s, ctx, action, args).await?;
            let (o, _) = s.after(ctx, what, args).await?;
            let mut out = ToolOutput::ok(o.text());
            out.is_error = o.failed();
            Ok(out)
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
    fn category(&self) -> Option<&str> {
        Some("screen")
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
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
        anybot_tools::guarded(vec![tool], check)
    }
}
