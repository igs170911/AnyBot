//! `open_app`: open a program, or a file or web address in it, and wait for its window.

use anybot_tools::ToolContext;
use serde_json::Value;

use super::text;
use crate::act::send;
use crate::backend::Act;
use crate::screen::{Facts, Screen};
use crate::words;

/// How long `open_app` waits for the program's window (a cold LibreOffice takes ten seconds and more).
const OPEN_WAIT: std::time::Duration = std::time::Duration::from_secs(20);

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

pub(super) async fn open_app(
    s: &Screen,
    ctx: &ToolContext,
    args: &Value,
) -> Result<String, String> {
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
