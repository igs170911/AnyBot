//! What the `browser` tool does on the system browser (Safari, Firefox): open, read,
//! screenshot, back, click, type, scroll, wait. Everything else needs a Chrome-family
//! browser and says so (and offers to download one).

use std::time::Duration;

use anybot_tools::{GateCall, ToolContext, ToolOutput, Verdict};
use serde_json::{Value, json};

use super::{Driver, Kind};
use crate::act::{LOOK, Snapshot, arg, int, normalize, num, open_wait};
use crate::error::{Error, Result};
use crate::page::COMMON;
use crate::pool::Browser;
use crate::read::{self, Mode};
use crate::shot;
use crate::words;

const SYS: &str = include_str!("../js/sys.js");
const TARGET: &str = include_str!("../js/target.js");

/// The actions the system browsers do.
const SUPPORTED: &[&str] = &[
    "open",
    "read",
    "screenshot",
    "back",
    "click",
    "type",
    "scroll",
    "wait",
];

/// The expression that runs `body` (as a function of `opts`, with the helpers `AB`) and gives its value as JSON text.
fn script(body: &str, opts: &Value) -> String {
    format!("JSON.stringify((function(opts){{var AB={COMMON};\n{body}\n}})({opts}))")
}

async fn eval(driver: &Driver, body: &str, opts: &Value) -> Result<Value> {
    let text = driver.eval(&script(body, opts)).await?;
    serde_json::from_str(&text).map_err(|e| Error::Cdp(e.to_string()))
}

async fn look(driver: &Driver) -> Snapshot {
    // a page that is changing under the script gets a second look
    for _ in 0..3 {
        if let Ok(text) = driver.eval(&format!("JSON.stringify({LOOK})")).await
            && let Ok(v) = serde_json::from_str::<Value>(&text)
        {
            return Snapshot::parse(&v);
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    Snapshot::parse(&Value::Null)
}

async fn address(driver: &Driver) -> String {
    driver.eval("location.href").await.unwrap_or_default()
}

/// Ask the gate about `args` as a call of `browser`.
async fn permit(browser: &Browser, ctx: &ToolContext, args: Value) -> Result<()> {
    let call = GateCall {
        bot_id: ctx.bot_id,
        thread_id: ctx.thread_id,
        turn_id: ctx.turn_id,
        step: ctx.step,
        call_id: format!("{}~sys", ctx.call_id),
        tool: "browser".to_owned(),
        category: Some("browser".to_owned()),
        args,
        stop: ctx.stop.clone(),
    };
    match browser.gate().check(&call).await {
        Verdict::Allow(_) => Ok(()),
        Verdict::Deny(why) => Err(Error::Other(why)),
    }
}

/// The page may not be somewhere that is always refused (this machine, the local network); if
/// it ended up there (a link, a redirect), it is sent away from it.
async fn keep_out(driver: &Driver) -> Result<()> {
    let now = address(driver).await;
    if let Some(why) = crate::guard::hard_block(&now) {
        let _ = driver.navigate("about:blank").await;
        return Err(Error::Other(why));
    }
    Ok(())
}

/// What a step changed, after the page had a moment.
async fn report(driver: &Driver, before: &Snapshot) -> Result<String> {
    tokio::time::sleep(Duration::from_millis(700)).await;
    keep_out(driver).await?;
    Ok(look(driver).await.changes_since(before))
}

async fn open(
    browser: &Browser,
    driver: &Driver,
    args: &Value,
    ctx: &ToolContext,
) -> Result<ToolOutput> {
    let raw = arg(args, "url").ok_or_else(|| Error::Other(words::need("url")))?;
    let url = normalize(raw).ok_or_else(|| Error::Other(words::BAD_URL.to_owned()))?;
    if let Some(why) = crate::guard::hard_block(&url) {
        return Err(Error::Other(why));
    }
    permit(browser, ctx, json!({ "action": "open", "url": url }))
        .await
        .map_err(|e| match e {
            Error::Other(why) => Error::Other(words::blocked_by_gate(&url, &why)),
            other => other,
        })?;
    let wait = open_wait(browser).await;
    let loaded = tokio::time::timeout(wait, driver.navigate(&url)).await;
    if let Ok(Err(e)) = loaded {
        return Err(e);
    }
    keep_out(driver).await?;
    let now = look(driver).await;
    let (url, title) = now.address_title();
    let mut text = words::opened(&url, &title);
    if loaded.is_err() {
        text.push('\n');
        text.push_str(&words::still_loading(wait.as_secs()));
    }
    Ok(ToolOutput::ok(text))
}

async fn read(driver: &Driver, args: &Value) -> Result<ToolOutput> {
    let mode = Mode::parse(arg(args, "mode"));
    let query = arg(args, "query").filter(|_| mode == Mode::Find);
    let from = int(args, "from").unwrap_or(0);
    let v = eval(driver, read::SCRIPT, &read::scan_opts(query, from)).await?;
    Ok(ToolOutput::ok(read::render(&v, mode, from)))
}

async fn screenshot(driver: &Driver, args: &Value, ctx: &ToolContext) -> Result<ToolOutput> {
    let boxes = args.get("boxes").and_then(Value::as_bool) != Some(false);
    if boxes {
        eval(driver, read::SCRIPT, &read::scan_opts(None, 0)).await?;
        driver
            .eval(&format!("JSON.stringify(({})(true) || null)", shot::BOXES))
            .await?;
    }
    // password and card fields are covered in the picture whether or not the boxes are drawn
    let mask = format!(
        "JSON.stringify((function(){{var AB={COMMON};return ({})(true) || null;}})())",
        shot::MASK
    );
    let masked = driver.eval(&mask).await;
    let png = driver.screenshot().await;
    if masked.is_ok() {
        let off = mask.replace("(true)", "(false)");
        let _ = driver.eval(&off).await;
    }
    if boxes {
        let _ = driver
            .eval(&format!("JSON.stringify(({})(false) || null)", shot::BOXES))
            .await;
    }
    let shown = args.get("show").and_then(Value::as_bool) == Some(true);
    shot::deliver(ctx, png?, Vec::new(), boxes, shown).await
}

async fn back(driver: &Driver) -> Result<ToolOutput> {
    let before = look(driver).await;
    driver.back().await?;
    Ok(ToolOutput::ok(report(driver, &before).await?))
}

/// The element `args` names, found and scrolled into view.
struct Found {
    id: u64,
    label: String,
    tag: String,
    editable: bool,
    disabled: bool,
}

async fn locate(driver: &Driver, args: &Value) -> Result<Found> {
    let (id, text) = (int(args, "id"), arg(args, "text"));
    let v = eval(driver, TARGET, &json!({ "id": id, "text": text })).await?;
    if v.get("found").and_then(Value::as_bool) != Some(true) {
        return Err(match (id, text) {
            (Some(n), _) => Error::NoElement(n.to_string(), true),
            (None, Some(t)) => Error::NoElement(t.to_owned(), false),
            (None, None) => Error::Other(words::need("id")),
        });
    }
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let flag = |k: &str| v.get(k).and_then(Value::as_bool) == Some(true);
    Ok(Found {
        id: v.get("id").and_then(Value::as_u64).unwrap_or(0),
        label: s("label"),
        tag: s("tag"),
        editable: flag("editable"),
        disabled: flag("disabled"),
    })
}

/// Ask the gate about the button or field by its own words, when the model named it by number.
async fn ask_label(
    browser: &Browser,
    driver: &Driver,
    ctx: &ToolContext,
    action: &str,
    args: &Value,
    label: &str,
) -> Result<()> {
    if arg(args, "text").is_some() {
        return Ok(());
    }
    let url = address(driver).await;
    permit(
        browser,
        ctx,
        json!({ "action": action, "url": url, "text": label }),
    )
    .await
}

async fn click(
    browser: &Browser,
    driver: &Driver,
    args: &Value,
    ctx: &ToolContext,
) -> Result<ToolOutput> {
    let t = locate(driver, args).await?;
    if crate::send::is_send_word(&t.label) {
        return Err(Error::Other(words::SEND_NEEDS_CHROME.to_owned()));
    }
    ask_label(browser, driver, ctx, "click", args, &t.label).await?;
    if t.disabled {
        return Err(Error::Other(words::is_disabled(&t.label)));
    }
    let before = look(driver).await;
    eval(driver, SYS, &json!({ "op": "click", "id": t.id })).await?;
    Ok(ToolOutput::ok(report(driver, &before).await?))
}

async fn type_text(
    browser: &Browser,
    driver: &Driver,
    args: &Value,
    ctx: &ToolContext,
) -> Result<ToolOutput> {
    if args.get("secret").is_some() {
        return Err(Error::Other(words::needs_chrome("type secret", false)));
    }
    let value = args
        .get("value")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Other(words::need("value")))?;
    let t = locate(driver, args).await?;
    if !t.editable {
        return Err(Error::Other(words::not_editable(&t.label)));
    }
    let submit = args.get("submit").and_then(Value::as_bool) == Some(true);
    // Enter in a multi-line box can send a post; that check needs a Chrome-family browser
    if submit && t.tag != "input" {
        return Err(Error::Other(words::SEND_NEEDS_CHROME.to_owned()));
    }
    ask_label(browser, driver, ctx, "type", args, &t.label).await?;
    let before = look(driver).await;
    let clear = args.get("clear").and_then(Value::as_bool) != Some(false);
    let opts =
        json!({ "op": "type", "id": t.id, "value": value, "clear": clear, "submit": submit });
    let done = eval(driver, SYS, &opts).await?;
    let mut out = if submit {
        report(driver, &before).await?
    } else {
        look(driver).await.changes_since(&before)
    };
    let shown = if done.get("secret").and_then(Value::as_bool) == Some(true) {
        words::FILLED.trim().to_owned()
    } else {
        done.get("value")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    out.push('\n');
    out.push_str(&words::field_now(&t.label, &shown));
    Ok(ToolOutput::ok(out))
}

async fn scroll(driver: &Driver, args: &Value) -> Result<ToolOutput> {
    let direction = arg(args, "direction").unwrap_or("down");
    let v = eval(
        driver,
        SYS,
        &json!({ "op": "scroll", "direction": direction }),
    )
    .await?;
    let n = |k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
    Ok(ToolOutput::ok(words::sys_scrolled(n("y"), n("max"))))
}

async fn wait(args: &Value, ctx: &ToolContext) -> ToolOutput {
    let secs = num(args, "seconds").unwrap_or(1.0).clamp(0.0, 60.0);
    let mut stop = ctx.stop.clone();
    tokio::select! {
        () = tokio::time::sleep(Duration::from_secs_f64(secs)) => ToolOutput::ok(words::waited_secs(secs)),
        _ = stop.wait_for(|v| *v) => ToolOutput::error(words::WAIT_STOPPED),
    }
}

async fn step(
    browser: &Browser,
    driver: &Driver,
    action: &str,
    args: &Value,
    ctx: &ToolContext,
) -> Result<ToolOutput> {
    match action {
        "open" => open(browser, driver, args, ctx).await,
        "read" => read(driver, args).await,
        "screenshot" => screenshot(driver, args, ctx).await,
        "back" => back(driver).await,
        "click" => click(browser, driver, args, ctx).await,
        "type" => type_text(browser, driver, args, ctx).await,
        "scroll" => scroll(driver, args).await,
        _ => Ok(wait(args, ctx).await),
    }
}

/// Run `action` on the system browser `kind`, starting it for the first `open`.
pub(crate) async fn run(
    browser: &Browser,
    kind: Kind,
    action: &str,
    args: &Value,
    ctx: &ToolContext,
) -> Result<ToolOutput> {
    if !SUPPORTED.contains(&action) {
        return browser.needs_chrome(action, ctx).await;
    }
    let mut slot = browser.inner.sys.lock().await;
    if slot.is_none() {
        if action != "open" {
            return Err(Error::NoTab);
        }
        let driver = browser.system_driver(kind, ctx).await?;
        *slot = Some(driver);
    }
    let Some(driver) = slot.as_ref() else {
        return Err(Error::Closed);
    };
    let out = step(browser, driver, action, args, ctx).await;
    if matches!(out, Err(Error::Closed | Error::Timeout(_))) {
        // the browser went away: the next open starts a fresh one
        if let Some(gone) = slot.take() {
            gone.shutdown().await;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-br-1
    #[test]
    fn a_script_is_wrapped_to_give_json_text_with_the_helpers() {
        let s = script("return opts.n;", &json!({ "n": 3 }));
        assert!(s.starts_with("JSON.stringify((function(opts){var AB="));
        assert!(s.ends_with("})({\"n\":3}))"));
    }

    #[test]
    fn what_the_system_browsers_do_is_a_short_list_without_the_chrome_only_actions() {
        for a in [
            "open",
            "read",
            "screenshot",
            "back",
            "click",
            "type",
            "scroll",
            "wait",
        ] {
            assert!(SUPPORTED.contains(&a), "{a}");
        }
        for a in [
            "hover", "press", "select", "upload", "download", "dialog", "eval", "sent", "tabs",
        ] {
            assert!(!SUPPORTED.contains(&a), "{a}");
        }
    }
}
