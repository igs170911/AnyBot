//! The everyday jobs: a web page in Chromium and a document in LibreOffice Writer.

use std::time::Duration;

use anybot_tools::ToolOutput;
use serde_json::json;

use crate::harness::{Eval, id_of, title_of};

const HOME: &str = r#"<!doctype html><meta charset=utf-8><title>Home Page</title>
<h1>AnyBot evaluation</h1>
<p><a href="two.html">Go to page two</a></p>
<form onsubmit="return false"><input id=q placeholder="Type here" oninput="document.title='typed:'+this.value"></form>
<p style="font-size:30px">The quick brown fox jumps over the lazy dog</p>
<div style="height:3000px">tall</div><p>Bottom marker</p>
<script>
onscroll=()=>{document.title='scrolled:'+Math.round(scrollY)};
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

/// Open the browser, go to a page by its address, click, type Chinese, scroll, select by dragging, close.
pub async fn browser(e: &mut Eval) {
    let _ = std::fs::write(e.dir.join("home.html"), HOME);
    let _ = std::fs::write(e.dir.join("two.html"), TWO);
    let home = e.dir.join("home.html");
    let url = format!("file://{}", home.display());
    let cases = [(
        "chromium",
        json!({"action":"open_app","app":"chromium","file":url}),
    )];
    for (label, args) in cases {
        e.step(&format!("open browser ({label})"), args, any).await;
    }
    pause(2500).await;
    let shot = e
        .step(
            "look at the page",
            json!({"action":"screenshot"}),
            title_has("Home Page"),
        )
        .await;
    typing(e).await;
    // click the link by its number
    let link = id_of(&shot.text, "Go to page two");
    let args = match link {
        Some(id) => json!({"action":"click","id":id}),
        None => json!({"action":"click","name":"Go to page two"}),
    };
    e.step("click the link by number", args, title_has("Page Two"))
        .await;
    // the address bar: ctrl+l, the address, enter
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
    let shot = e
        .step("look again", json!({"action":"screenshot"}), any)
        .await;
    let field = id_of(&shot.text, "Type here");
    let args = match field {
        Some(id) => json!({"action":"type","id":id,"text":"你好 AnyBot 123"}),
        None => json!({"action":"type","name":"Type here","text":"你好 AnyBot 123"}),
    };
    e.step(
        "type Chinese into the field",
        args,
        title_has("typed:你好 AnyBot 123"),
    )
    .await;
    e.step(
        "scroll down",
        json!({"action":"scroll","direction":"down","amount":10}),
        title_has("scrolled:"),
    )
    .await;
    e.step(
        "scroll up",
        json!({"action":"scroll","direction":"up","amount":20}),
        any,
    )
    .await;
    drag_select(e).await;
    e.step("close the tab", json!({"action":"key","key":"ctrl+w"}), any)
        .await;
    pause(500).await;
}

/// Select a sentence of the page by dragging over it (the sentence's place is read from the elements, else a guess).
async fn drag_select(e: &mut Eval) {
    let shot = e
        .step("look before the drag", json!({"action":"screenshot"}), any)
        .await;
    let line = shot
        .text
        .lines()
        .find(|l| l.contains("The quick brown fox"));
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
    let args = json!({"action":"drag","x":x - 150,"y":y,"to_x":x + 150,"to_y":y});
    e.step("drag across the sentence", args, title_has("sel:"))
        .await;
}

/// Open a document in Writer, type, save, read the file back, close.
pub async fn writer(e: &mut Eval) {
    let file = e.dir.join("hello.fodt");
    let body = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" office:version=\"1.3\" office:mimetype=\"application/vnd.oasis.opendocument.text\"><office:body><office:text><text:p>start</text:p></office:text></office:body></office:document>";
    let _ = std::fs::write(&file, body);
    let args = json!({"action":"open_app","app":"soffice","file":file.display().to_string()});
    e.step("open Writer with a file", args, any).await;
    pause(4000).await;
    e.step("look at Writer", json!({"action":"screenshot"}), any)
        .await;
    e.step(
        "move to the end of the text",
        json!({"action":"key","key":"ctrl+End"}),
        any,
    )
    .await;
    let text = "AnyBot 評測 123 ok";
    e.step("type text", json!({"action":"type","text":text}), any)
        .await;
    e.step("save", json!({"action":"key","key":"ctrl+s"}), any)
        .await;
    pause(1500).await;
    e.step("look after saving", json!({"action":"screenshot"}), any)
        .await;
    let saved = std::fs::read_to_string(&file).unwrap_or_default();
    let ok = saved.contains(text);
    eprintln!("file holds the text: {ok}");
    e.step("close Writer", json!({"action":"key","key":"ctrl+q"}), any)
        .await;
    pause(1000).await;
    let last = e.rows.last().map_or(0, |r| r.n);
    if let Some(r) = e.rows.iter_mut().find(|r| r.n == last) {
        r.note = format!("file holds the typed text: {ok}");
        r.ok = r.ok && ok;
    }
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
