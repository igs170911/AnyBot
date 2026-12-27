//! Moving data in and out of the page: upload, download and the read-only eval.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anybot_tools::paths::{real_path, work_dir};
use anybot_tools::{ToolContext, ToolOutput};
use serde_json::{Value, json};

use super::nav::{normalize, page_of};
use super::step::{left_click, locate};
use super::{Snapshot, arg, report};
use crate::error::{Error, Result};
use crate::page::Page;
use crate::pool::Browser;
use crate::words;

/// The most characters an eval reports.
const EVAL_MAX: usize = 20_000;
/// The longest a download is waited for.
const DOWNLOAD_MAX: Duration = Duration::from_secs(60);

fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}

/// Run `args.js` in the page; the browser refuses anything that would change it.
async fn eval(page: &Page, args: &Value) -> Result<String> {
    let js = arg(args, "js").ok_or_else(|| Error::Other(words::need("js")))?;
    if page.state().has_secret() {
        return Err(Error::Other(words::EVAL_AFTER_SECRET.to_owned()));
    }
    match page.evaluate_as(js, true).await {
        Ok(v) => {
            let text = match v {
                Value::String(s) => s,
                other => other.to_string(),
            };
            let mut cut: String = text.chars().take(EVAL_MAX).collect();
            let all = text.chars().count();
            if all > EVAL_MAX {
                cut.push_str(&words::eval_cut(all));
            }
            Ok(words::eval_result(&cut))
        }
        Err(Error::Other(why)) if why.contains("side-effect") => {
            Err(Error::Other(words::EVAL_WRITES.to_owned()))
        }
        Err(e) => Err(e),
    }
}

/// Put the file `args.path` into the file field `args.id` or `args.text`.
async fn upload(page: &Page, args: &Value, ctx: &ToolContext) -> Result<String> {
    let raw = arg(args, "path").ok_or_else(|| Error::Other(words::need("path")))?;
    let work = work_dir(&ctx.db, ctx.bot_id, Some(ctx.thread_id), &home()).await;
    let path = real_path(raw, &home(), &work);
    if !path.is_file() {
        return Err(Error::Other(words::no_such_file(
            &path.display().to_string(),
        )));
    }
    // the file is read like read_file is: the same gate, the same path
    page.ask_file(&path.display().to_string())
        .await
        .map_err(Error::Other)?;
    let t = locate(page, args).await?;
    let sel = format!("document.querySelector('[data-anybot-id=\"{}\"]')", t.id);
    let obj = page
        .cmd("Runtime.evaluate", json!({ "expression": sel }))
        .await?;
    let id = obj.pointer("/result/objectId").and_then(Value::as_str);
    let is_file = page
        .evaluate(&format!(
            "(function(e){{return !!e && e.type === 'file'}})({sel})"
        ))
        .await?;
    let (Some(id), Some(true)) = (id, is_file.as_bool()) else {
        return Err(Error::Other(words::NOT_FILE_INPUT.to_owned()));
    };
    let files = json!([path.display().to_string()]);
    page.cmd(
        "DOM.setFileInputFiles",
        json!({ "objectId": id, "files": files }),
    )
    .await?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    Ok(words::uploaded(&t.label, &name.unwrap_or_default()))
}

/// A name that stays inside the folder it is saved in.
fn safe_name(raw: &str) -> String {
    let base = Path::new(raw).file_name().map_or_else(String::new, |n| {
        n.to_string_lossy().trim_start_matches('.').to_owned()
    });
    if base.is_empty() {
        "download".to_owned()
    } else {
        base
    }
}

/// What a finished download left: where it is and how big.
async fn wait_download(
    page: &Page,
    started: tokio::sync::broadcast::Receiver<crate::Event>,
) -> Result<(String, String)> {
    let mut events = started;
    let mut name = String::new();
    let mut guid = String::new();
    let end = tokio::time::Instant::now() + DOWNLOAD_MAX;
    while let Ok(Ok(ev)) = tokio::time::timeout_at(end, events.recv()).await {
        match ev.method.as_str() {
            // the person may be downloading something of their own
            "Browser.downloadWillBegin"
                if !page.cdp.is_persons()
                    || ev.params.get("frameId").and_then(Value::as_str)
                        == Some(&page.tab.target_id) =>
            {
                let text = |k: &str| {
                    ev.params
                        .get(k)
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned()
                };
                name = text("suggestedFilename");
                guid = text("guid");
            }
            "Browser.downloadProgress"
                if ev.params.get("guid").and_then(Value::as_str) == Some(&guid) =>
            {
                match ev.params.get("state").and_then(Value::as_str) {
                    Some("completed") => return Ok((name, guid)),
                    Some("canceled") => {
                        return Err(Error::Other(words::download_failed("canceled")));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        if page.state().dialog().is_some() {
            return Err(Error::Dialog);
        }
    }
    Err(Error::Other(words::download_failed("timeout")))
}

/// Start the download and wait for it; the name of the file.
async fn fetch_file(page: &Page, args: &Value, url: Option<&str>) -> Result<String> {
    let events = page.cdp.subscribe();
    if let Some(u) = url {
        let a = json!({ "url": u });
        page.evaluate(&format!(
            "(function(o){{var a=document.createElement('a');a.href=o.url;a.download='';document.body.appendChild(a);a.click();a.remove()}})({a})"
        ))
        .await?;
    } else {
        let t = locate(page, args).await?;
        left_click(page, &t).await?;
    }
    wait_download(page, events).await.map(|(name, _)| name)
}

/// Save what a link or `args.url` leads to in the Bot's work folder.
async fn download(page: &Page, args: &Value, ctx: &ToolContext) -> Result<String> {
    let work = work_dir(&ctx.db, ctx.bot_id, Some(ctx.thread_id), &home()).await;
    tokio::fs::create_dir_all(&work)
        .await
        .map_err(|e| Error::Other(e.to_string()))?;
    let url = match arg(args, "url") {
        Some(u) => Some(normalize(u).ok_or_else(|| Error::Other(words::BAD_URL.to_owned()))?),
        None => None,
    };
    if url.is_none() && args.get("id").is_none() && arg(args, "text").is_none() {
        return Err(Error::Other(words::DOWNLOAD_NOTHING.to_owned()));
    }
    let dir = work.display().to_string();
    let behavior = json!({ "behavior": "allow", "downloadPath": dir, "eventsEnabled": true });
    page.cdp
        .call("Browser.setDownloadBehavior", behavior, None)
        .await?;
    let got = fetch_file(page, args, url.as_deref()).await;
    if page.cdp.is_persons() {
        // the person's own downloads go where they did before
        let back = json!({ "behavior": "default" });
        let _ = page
            .cdp
            .call("Browser.setDownloadBehavior", back, None)
            .await;
    }
    let name = got?;
    let mut saved = work.join(safe_name(&name));
    if let Some(want) = arg(args, "path") {
        let to = work.join(safe_name(want));
        if tokio::fs::rename(&saved, &to).await.is_ok() {
            saved = to;
        }
    }
    let bytes = tokio::fs::metadata(&saved).await.map_or(0, |m| m.len());
    Ok(words::downloaded(&saved.display().to_string(), bytes))
}

/// Run one of upload, download, eval.
pub async fn run(
    browser: &Browser,
    action: &str,
    args: &Value,
    ctx: &ToolContext,
) -> Result<ToolOutput> {
    let page = page_of(browser, args, ctx).await?;
    if page.state().dialog().is_some() {
        return Err(Error::Dialog);
    }
    let before = Snapshot::of(&page).await;
    let text = match action {
        "eval" => eval(&page, args).await?,
        "upload" => {
            let said = upload(&page, args, ctx).await?;
            format!("{said}\n{}", report(&page, &before).await)
        }
        _ => download(&page, args, ctx).await?,
    };
    Ok(ToolOutput::ok(text))
}

#[cfg(test)]
mod tests {
    use super::safe_name;

    #[test]
    fn a_saved_name_never_leaves_the_folder() {
        assert_eq!(safe_name("../../etc/passwd"), "passwd");
        assert_eq!(safe_name(".hidden"), "hidden");
        assert_eq!(safe_name("a/b.txt"), "b.txt");
        assert_eq!(safe_name(""), "download");
    }
}
