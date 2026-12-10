//! A Bot on a desktop of its own (Linux, Xvfb): while "another Bot" has the person's screen, this one opens a text
//! editor on its own desktop, types and saves; the file is the person's (same home, same disk), the window is on the
//! Bot's display and never on the person's.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anybot_screen::{Desks, Provision, Screen, pinned};
use anybot_tools::test_support::{AcceptAll, AllowAll};
use anybot_tools::{BoxFuture, PermitCheck, Tool, ToolContext, ToolOutput};
use serde_json::{Value, json};

use crate::harness::{Eval, root};

/// Who has the person's screen in this scenario.
const HOLDER: &str = "另一個 Bot";
/// What the Bot types.
const TEXT: &str = "typed on the bot's own desktop";

/// The `computer` tool of a Bot sent to its own desktop because [`HOLDER`] has the person's screen.
struct OnDesk {
    screen: Screen,
    check: Arc<dyn PermitCheck>,
}

impl Tool for OnDesk {
    fn name(&self) -> &str {
        "computer"
    }
    fn description(&self) -> &str {
        ""
    }
    fn schema(&self) -> Value {
        json!({})
    }
    fn run(&self, args: Value, ctx: ToolContext) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            match self
                .screen
                .run_on_desk(args, ctx, &self.check, Some(HOLDER))
                .await
            {
                Ok(Some(out)) => out,
                Ok(None) => ToolOutput::error("not on a desktop of its own"),
                Err(why) => ToolOutput::error(format!("no own desktop: {why:?}")),
            }
        })
    }
}

fn any(_: &ToolOutput) -> Result<(), String> {
    Ok(())
}

/// The windows named `name` on X display `display` (`xdotool`, with the person's cookie or the desk's).
fn windows_on(display: &str, auth: Option<&Path>, name: &str) -> usize {
    let mut c = std::process::Command::new("xdotool");
    c.args(["search", "--name", name]).env("DISPLAY", display);
    if let Some(a) = auth {
        c.env("XAUTHORITY", a);
    }
    let out = c.output().unwrap_or_else(|e| {
        unreachable!("xdotool is needed to count windows (pacman -S xdotool): {e}")
    });
    String::from_utf8_lossy(&out.stdout).lines().count()
}

/// The display `:N` the first answer named.
fn desk_name(text: &str) -> Option<String> {
    let at = text.find("自己的桌面 :")? + "自己的桌面 ".len();
    let tail = &text[at..];
    let end = tail[1..]
        .find(|c: char| !c.is_ascii_digit())
        .map_or(tail.len(), |i| i + 1);
    Some(tail[..end].to_owned())
}

pub async fn on_its_own_desktop(e: &mut Eval) {
    let desks_dir = root().join("desks");
    let provision = Provision::new(root().join("data").join("tools"), None, pinned());
    let open = anybot_screen::xvfb_desk::opener(provision, desks_dir.clone(), None)
        .unwrap_or_else(|| unreachable!("this computer has no Xvfb (the need own_desktop)"));
    let desks = Desks::new(open);
    let screen = Screen::new(e.native.clone(), Arc::new(AllowAll)).with_desks(desks.clone());
    let check: Arc<dyn PermitCheck> = Arc::new(AcceptAll);
    e.tool = Arc::new(OnDesk { screen, check });
    e.own_desk = true;
    let file = e.dir.join("desk-note.txt");
    let _ = std::fs::write(&file, "");
    let args =
        json!({"action":"open_app","app":"gnome-text-editor","file":file.display().to_string()});
    let first = e
        .step("open the text editor on its own desktop", args, any)
        .await;
    let told = first.text.contains("自己的桌面") && first.text.contains(HOLDER);
    e.mark_last(told, &format!("told it is on its own desktop: {told}"));
    let desk = desk_name(&first.text).unwrap_or_default();
    e.wait_for("the editor shows the file", "desk-note", 30)
        .await;
    let typing = json!({"action":"type","text":TEXT});
    e.step("type into the document", typing, any).await;
    e.step("save", json!({"action":"key","key":"ctrl+s"}), any)
        .await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let saved = std::fs::read_to_string(&file).unwrap_or_default();
    let ok = saved.contains(TEXT);
    e.mark_last(
        ok,
        &format!("the person's file on disk holds the text: {ok} ({saved:?})"),
    );
    // where the window is: on the Bot's display, not on the person's
    let auth = std::fs::read_dir(&desks_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path())
        .find(|p| p.ends_with(format!("xauthority-{}", desk.trim_start_matches(':'))));
    let on_desk = windows_on(&desk, auth.as_deref(), "desk-note");
    let home = std::env::home_dir().unwrap_or_default();
    let persons: usize = [":0", ":1", ":3"]
        .iter()
        .filter(|d| **d != desk)
        .map(|d| windows_on(d, Some(&home.join(".Xauthority")), "desk-note"))
        .sum();
    e.step(
        "look at its own desktop",
        json!({"action":"screenshot"}),
        any,
    )
    .await;
    let apart = on_desk > 0 && persons == 0;
    desks.close_all().await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let gone = !Path::new("/tmp/.X11-unix")
        .join(format!("X{}", desk.trim_start_matches(':')))
        .exists();
    e.mark_last(
        apart && gone,
        &format!(
            "windows named desk-note: {on_desk} on {desk}, {persons} on the person's displays; {desk} closed afterwards: {gone}"
        ),
    );
}
