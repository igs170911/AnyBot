//! `open_app`: open a program, or a file or web address in it, and wait for its window.

use anybot_tools::ToolContext;
use serde_json::Value;

use super::text;
use crate::act::send;
use crate::backend::Act;
use crate::screen::{Facts, Screen};
use crate::words;
use crate::{page_words, pages};

/// How long `open_app` waits for the program's window (a cold LibreOffice takes ten seconds and more).
const OPEN_WAIT: std::time::Duration = std::time::Duration::from_secs(20);

/// What a browser opened by its name alone shows, with the cursor in the address bar.
const BLANK: &str = "about:blank";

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
    let work = anybot_tools::paths::work_dir(&ctx.db, ctx.bot_id, Some(ctx.thread_id), &home).await;
    let path = anybot_tools::paths::real_path(raw, &home, &work);
    Ok(path.to_string_lossy().into_owned())
}

/// Infer `"browser"` when `app` is omitted but `file` is clearly a web URL or HTML file.
fn infer_app(file: Option<&str>) -> Option<&'static str> {
    let raw = file?.trim();
    let lower = raw.to_ascii_lowercase();
    let is_web = lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("file://")
        || lower.ends_with(".html")
        || lower.ends_with(".htm");
    is_web.then_some("browser")
}

pub(super) async fn open_app(
    s: &Screen,
    ctx: &ToolContext,
    args: &Value,
) -> Result<String, String> {
    let raw_file = text(args, "file");
    let name = text(args, "app")
        .or_else(|| infer_app(raw_file))
        .ok_or(words::NEED_APP)?
        .to_owned();
    let file = match raw_file {
        Some(raw) => Some(readable_file(s, ctx, raw).await?),
        None => None,
    };
    // what is open already is gone back to; the rules know it by its program, whatever title it was asked by
    let window = match raw_file {
        None => super::switch::open_window(s, ctx, &name).await,
        Some(_) => None,
    };
    let f = Facts {
        app: window.as_ref().map_or(&name, |w| &w.app).to_lowercase(),
        title: String::new(),
        text: String::new(),
    };
    s.ask(ctx, "operate", &f).await?;
    match window {
        Some(_) => s.posting().whole.clicked(ctx.bot_id, None, false),
        None => s.posting().whole.clear(ctx.bot_id),
    }
    let keep = args.get("keep").and_then(Value::as_bool) == Some(true);
    if let Some(w) = &window
        && super::switch::raise(s, ctx.bot_id, w).await?
    {
        s.pages().taken_up(ctx, w.id, keep);
        return Ok(told(&words::switched(&w.app, &w.title), keep));
    }
    // a page, or a browser with none asked for: in a window of the Bot's own (INV-screen-11)
    let page = pages::means_browser(&name) && (raw_file.is_none() || infer_app(raw_file).is_some());
    if !page {
        let file = Page {
            file,
            ..Page::default()
        };
        return open_and_wait(s, &name, file).await.map(|(t, _)| t);
    }
    let plan = pages::plan(s, ctx, keep).await;
    let bot = bot_name(ctx).await;
    let page = Page {
        file: file.or_else(|| Some(BLANK.to_owned())),
        new_window: plan.new_window(),
        // the browser's profile that is called as the Bot is
        profile: bot.clone(),
    };
    let (said, act) = open_and_wait(s, &name, page).await?;
    if keep {
        pages::show(s, ctx, &plan).await;
        return Ok(format!("{said}{}", page_words::KEPT));
    }
    let Some(own) = pages::claim(s, ctx, plan, &act).await else {
        return Ok(said);
    };
    let note = page_words::OWN_WINDOW;
    // a browser with several profiles ends its windows' titles with the profile's name
    let mine = bot.filter(|b| own.title.ends_with(&format!(" - {b}")));
    let profile = mine.map(|b| page_words::own_profile(&b));
    Ok(format!("{said}{}{note}", profile.unwrap_or_default()))
}

/// What was done, and that the window stays when it is to be kept.
fn told(done: &str, keep: bool) -> String {
    let note = if keep { page_words::KEPT } else { "" };
    format!("{}{note}", words::done(done))
}

/// What a program is opened with.
#[derive(Default)]
struct Page {
    file: Option<String>,
    new_window: bool,
    profile: Option<String>,
}

/// The name of the Bot that calls.
async fn bot_name(ctx: &ToolContext) -> Option<String> {
    let bot = ctx.db.get_bot(ctx.bot_id).await.ok()??;
    Some(bot.name)
}

/// Have the program opened and wait for its window; what to say, and what was sent.
async fn open_and_wait(s: &Screen, name: &str, page: Page) -> Result<(String, Act), String> {
    let before = s.front().await.ok();
    let act = Act::OpenApp {
        name: name.to_owned(),
        file: page.file,
        new_window: page.new_window,
        profile: page.profile,
    };
    send(s, act.clone()).await?;
    let end = std::time::Instant::now() + OPEN_WAIT;
    loop {
        let front = s.front().await?;
        // the program is in front by the name it was asked for (or the browser standing in for it), or something new came to the front (a program's own
        // name often is not what it asked for: `soffice` shows up as `libreoffice-startcenter`)
        // a browser asked for may come up as another one (the one installed here stands in for it)
        let same_kind =
            crate::native_act::is_browser(name) && crate::native_act::is_browser(&front.program);
        if front.program.to_lowercase().contains(&name.to_lowercase())
            || same_kind
            || before.as_ref().is_some_and(|b| *b != front)
        {
            return Ok((words::done(&words::opened(name)), act));
        }
        if std::time::Instant::now() >= end {
            let said = words::opened_not_front(name, &front.program, OPEN_WAIT.as_secs());
            return Ok((said, act));
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::infer_app;

    #[test]
    fn infer_app_picks_browser_for_urls_and_html_only() {
        assert_eq!(infer_app(Some("https://example.com")), Some("browser"));
        assert_eq!(infer_app(Some("http://127.0.0.1:8080/")), Some("browser"));
        assert_eq!(infer_app(Some("file:///tmp/signup.html")), Some("browser"));
        assert_eq!(infer_app(Some("/work/index.HTML")), Some("browser"));
        assert_eq!(infer_app(Some("/work/notes.txt")), None);
        assert_eq!(infer_app(None), None);
    }
}
