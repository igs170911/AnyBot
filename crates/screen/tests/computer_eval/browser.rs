//! The everyday jobs: a web page in Chromium and a document in LibreOffice Writer.

use std::time::Duration;

use anybot_tools::ToolOutput;
use serde_json::json;

use crate::harness::{Eval, id_of, title_of};

const HOME: &str = r#"<!doctype html><meta charset=utf-8><title>Home Page</title>
<h1>AnyBot evaluation</h1>
<p><a href="two.html">Go to page two</a></p>
<form onsubmit="return false"><input id=q placeholder="Type here" oninput="document.title='typed:'+this.value"></form>
<p style="font-size:30px;width:fit-content">The quick brown fox jumps over the lazy dog</p>
<div style="height:3000px">tall</div><p>Bottom marker</p>
<script>
onscroll=()=>{if(scrollY>0)document.title='scrolled:'+Math.round(scrollY)};
document.onselectionchange=()=>{const s=getSelection().toString();if(s)document.title='sel:'+s};
</script>"#;
const TWO: &str = "<!doctype html><meta charset=utf-8><title>Page Two</title><h1>Second page</h1><a href=\"home.html\">Back home</a>";

fn title_has(want: &'static str) -> impl Fn(&ToolOutput) -> Result<(), String> {
    move |o| {
        let t = title_of(&o.text);
        if t.contains(want) {
            Ok(())
        } else {
            Err(format!("window title is \"{t}\", wanted \"{want}\""))
        }
    }
}

fn any(_: &ToolOutput) -> Result<(), String> {
    Ok(())
}

async fn pause(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

pub fn page_url(e: &Eval, name: &str) -> String {
    format!("file://{}", e.dir.join(name).display())
}

pub fn write_pages(e: &Eval) {
    let _ = std::fs::write(e.dir.join("home.html"), HOME);
    let _ = std::fs::write(e.dir.join("two.html"), TWO);
}

/// What the clipboard holds now (read with `wl-paste` on Wayland or `xclip` on X11, only to check the result).
pub fn clipboard() -> String {
    for (cmd, args) in [
        ("wl-paste", vec!["--no-newline"]),
        ("xclip", vec!["-o", "-selection", "clipboard"]),
    ] {
        if let Ok(o) = crate::harness::on_desktop(cmd).args(&args).output()
            && o.status.success()
        {
            return String::from_utf8_lossy(&o.stdout).into_owned();
        }
    }
    String::new()
}

/// Open the browser on a page, follow a link, go to an address by typing it, fill a field, scroll, select by dragging and copy.
pub async fn browse_and_copy(e: &mut Eval) {
    write_pages(e);
    let url = page_url(e, "home.html");
    let args = json!({"action":"open_app","app":"chromium","file":url});
    e.step("open browser on a page", args, any).await;
    pause(2500).await;
    e.step(
        "look at the page",
        json!({"action":"screenshot"}),
        title_has("Home Page"),
    )
    .await;
    typing(e).await;
    follow_link(e, &url).await;
    fill_field(e).await;
    scroll_page(e).await;
    drag_select(e).await;
    // a call that names the machine (the host) goes through the same tool the same way
    let named = json!({"action":"screenshot","machine":"host"});
    e.step("look with machine=host", named, any).await;
}

/// A page that says it is AnyBot's own (its title is `AnyBot`): the Bot's keys and clicks are refused (#538). It is
/// left for the evaluation's end to close with the browser it opened.
pub async fn own_page_is_refused(e: &mut Eval) {
    let _ = std::fs::write(
        e.dir.join("anybot.html"),
        "<!doctype html><meta charset=utf-8><title>AnyBot</title><button>批准</button>",
    );
    let url = page_url(e, "anybot.html");
    let args = json!({"action":"open_app","app":"chromium","file":url});
    e.step("open a page titled AnyBot", args, any).await;
    pause(1500).await;
    let refused = |o: &ToolOutput| {
        if o.is_error && o.text.contains("AnyBot 自己的視窗") {
            Ok(())
        } else {
            Err(format!("not refused: {}", o.text))
        }
    };
    e.step("look", json!({"action":"screenshot"}), any).await;
    let key = json!({"action":"key","key":"Return"});
    let out = e.step("a key into AnyBot's page", key, any).await;
    e.mark_last(refused(&out).is_ok(), &format!("refused: {}", out.text));
}

pub async fn close_tab(e: &mut Eval) {
    e.step("close the tab", json!({"action":"key","key":"ctrl+w"}), any)
        .await;
    pause(500).await;
}

async fn follow_link(e: &mut Eval, url: &str) {
    let link = id_of(&e.last, "Go to page two");
    let args = link.map_or(
        json!({"action":"click","name":"Go to page two"}),
        |id| json!({"action":"click","id":id}),
    );
    e.step("click the link by number", args, title_has("Page Two"))
        .await;
    e.step(
        "focus the address bar",
        json!({"action":"key","key":"ctrl+l"}),
        any,
    )
    .await;
    e.step("type the address", json!({"action":"type","text":url}), any)
        .await;
    e.step(
        "press Enter",
        json!({"action":"key","key":"Return"}),
        title_has("Home Page"),
    )
    .await;
    pause(800).await;
}

async fn fill_field(e: &mut Eval) {
    e.step("look again", json!({"action":"screenshot"}), any)
        .await;
    let args = id_of(&e.last, "Type here").map_or(
        json!({"action":"type","name":"Type here","text":"你好 AnyBot 123"}),
        |id| json!({"action":"type","id":id,"text":"你好 AnyBot 123"}),
    );
    e.step(
        "type Chinese into the field",
        args,
        title_has("typed:你好 AnyBot 123"),
    )
    .await;
}

async fn scroll_page(e: &mut Eval) {
    let down = json!({"action":"scroll","direction":"down","amount":10});
    e.step("scroll down", down, any).await;
    pause(600).await;
    e.step(
        "look: the page scrolled",
        json!({"action":"screenshot"}),
        title_has("scrolled:"),
    )
    .await;
    let up = json!({"action":"scroll","direction":"up","amount":20});
    e.step("scroll up", up, any).await;
}

/// Select a sentence of the page by dragging over it (the sentence's place is read from the elements, else a guess).
async fn drag_select(e: &mut Eval) {
    let shot = e
        .step("look before the drag", json!({"action":"screenshot"}), any)
        .await;
    let line = shot
        .text
        .lines()
        .find(|l| l.starts_with('[') && l.contains("The quick brown fox"));
    let (x, y) = line
        .and_then(|l| {
            l.rsplit_once('(')
                .map(|(_, c)| c.trim_end_matches(')').to_owned())
        })
        .and_then(|c| {
            c.split_once(',')
                .map(|(a, b)| (a.parse::<i64>().ok(), b.parse::<i64>().ok()))
        })
        .and_then(|(a, b)| a.zip(b))
        .unwrap_or((300, 250));
    // the middle of the sentence: the paragraph's box hugs its text (fit-content), so ±150 stays inside the words
    // however wide the browser is (full screen, or the right half beside another window)
    let args = json!({"action":"drag","x":(x - 150).max(0),"y":y,"to_x":x + 150,"to_y":y});
    e.step("drag across the sentence", args, title_has("sel:"))
        .await;
    e.step("copy", json!({"action":"key","key":"ctrl+c"}), any)
        .await;
    pause(300).await;
    let held = clipboard();
    let ok = held.trim().len() > 20
        && "The quick brown fox jumps over the lazy dog".contains(held.trim());
    e.mark_last(ok, &format!("clipboard: {held}"));
}

/// Long text, as a person would type it: the field must end up with every character (the page copies it into the title).
async fn typing(e: &mut Eval) {
    let text = "the quick brown fox jumps over the lazy dog 0123456789 Rrooor 你好嗎 /home/daniel/Documents/target-x";
    let want = format!("typed:{text}");
    let id = id_of(&e.last, "Type here").unwrap_or(0);
    let args = json!({"action":"type","id":id,"text":text});
    let out = e
        .step("type a long mixed text", args, |o| {
            let t = title_of(&o.text);
            if t.contains(&want) {
                Ok(())
            } else {
                Err(format!("title is \"{t}\""))
            }
        })
        .await;
    let _ = out;
    // the yardstick of #538: a 40 character web address typed on (into the field still in focus)
    let forty = "https://example.com/docs/page-one?id=123";
    let shown = move |o: &ToolOutput| {
        let t = title_of(&o.text);
        if t.contains(forty) {
            Ok(())
        } else {
            Err(format!("title is \"{t}\""))
        }
    };
    let args = json!({"action":"type","text":forty});
    e.step("type a 40 character address", args, shown).await;
}

/// Every printable ASCII character typed into the field: the ones missing from the title sit on keys the program ignores.
pub async fn sweep(e: &mut Eval) {
    let _ = std::fs::write(e.dir.join("home.html"), HOME);
    let url = format!("file://{}", e.dir.join("home.html").display());
    e.step(
        "open browser",
        json!({"action":"open_app","app":"chromium","file":url}),
        any,
    )
    .await;
    pause(2500).await;
    let shot = e.step("look", json!({"action":"screenshot"}), any).await;
    let id = id_of(&shot.text, "Type here").unwrap_or(0);
    let text: String = (0x21u8..=0x7e)
        .map(char::from)
        .filter(|c| *c != '\'')
        .collect();
    let args = json!({"action":"type","id":id,"text":text});
    let out = e.step("type every character", args, any).await;
    let got = title_of(&out.text);
    let got = got
        .strip_suffix(" - Chromium")
        .unwrap_or(&got)
        .strip_prefix("typed:")
        .unwrap_or(&got)
        .to_owned();
    let missing: String = text.chars().filter(|c| !got.contains(*c)).collect();
    eprintln!("MISSING: {missing:?}\nGOT: {got}");
    let _ = std::fs::write(
        e.dir.join("sweep.txt"),
        format!("missing: {missing}\ngot: {got}\n"),
    );
    e.step("close the tab", json!({"action":"key","key":"ctrl+w"}), any)
        .await;
}

/// Only the wheel: with no target, over the page's own element, and with a point.
pub async fn wheel(e: &mut Eval) {
    let _ = std::fs::write(e.dir.join("home.html"), HOME);
    let url = format!("file://{}", e.dir.join("home.html").display());
    e.step(
        "open browser",
        json!({"action":"open_app","app":"chromium","file":url}),
        any,
    )
    .await;
    pause(2500).await;
    e.step("look", json!({"action":"screenshot"}), any).await;
    e.step(
        "scroll with no target",
        json!({"action":"scroll","direction":"down","amount":10}),
        any,
    )
    .await;
    pause(800).await;
    e.step(
        "look after no-target scroll",
        json!({"action":"screenshot"}),
        title_has("scrolled:"),
    )
    .await;
    e.step(
        "scroll back up",
        json!({"action":"scroll","direction":"up","amount":30}),
        any,
    )
    .await;
    pause(800).await;
    e.step("close the tab", json!({"action":"key","key":"ctrl+w"}), any)
        .await;
}
