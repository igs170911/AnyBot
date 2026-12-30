//! Posting twice at one address on the real desktop (#685): the Bot types a reply and sends it in a real browser
//! (the page is served on this machine: no real site, no real account), the send is read back and written down; the
//! same words sent again at the same address are refused and never reach the page.

use std::time::Duration;

use anybot_tools::ToolOutput;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::harness::{Eval, title_of};

const WORDS: &str = "Nice post, thanks for sharing";

/// A post with a box to reply in; a send puts the words under the post, empties the box and counts the replies (the title stays, as on most sites).
const PAGE: &str = r#"<!doctype html><meta charset=utf-8><title>Thread</title>
<h1>Today's post</h1><p>What a nice day.</p>
<p><textarea id=box aria-label="Write a reply" rows=3 style="font-size:24px;width:80%"></textarea></p>
<p><button id=go style="font-size:24px">Reply</button></p><h2 id=cnt>Replies: 0</h2><div id=out></div>
<script>let n=0;go.onclick=()=>{if(!box.value.trim())return;const p=document.createElement('p');
p.textContent=box.value;out.appendChild(p);box.value='';n++;cnt.textContent='Replies: '+n}</script>"#;

/// A reply of three lines, the last two with a link.
const LINES: [&str; 3] = [
    "我家寶寶也是這樣，換這件就好了",
    "防踢被：https://s.shopee.tw/6AmGasI06z",
    "童裝：https://s.shopee.tw/W7lvyhJg2",
];

/// A post whose reply box holds paragraphs, as Threads' does, and loses the first one the first time it is written.
const RICH: &str = r#"<!doctype html><meta charset=utf-8><title>Thread</title><h1>Today's post</h1>
<div id=box contenteditable role=textbox aria-multiline=true aria-label="Write a reply" style="font-size:24px;width:80%;min-height:120px;border:1px solid"><p><br></p></div>
<p><button id=go style="font-size:24px">Reply</button></p><h2 id=cnt>Replies: 0</h2><div id=out></div>
<script>let n=0,lose=true;
box.onpaste=e=>{e.preventDefault();const t=e.clipboardData.getData('text/plain').split('\n');
box.innerHTML='';for(const l of t){const p=document.createElement('p');p.dir='auto';const s=document.createElement('span');s.textContent=l;p.appendChild(s);box.appendChild(p)}
if(lose){lose=false;setTimeout(()=>box.firstChild.remove(),100)}};
go.onclick=()=>{const t=[...box.children].map(p=>p.textContent).filter(x=>x);if(!t.length)return;
const p=document.createElement('p');p.textContent=t.join(' | ');out.appendChild(p);box.innerHTML='<p><br></p>';n++;cnt.textContent='Replies: '+n+' with '+t.length+' lines'}</script>"#;

/// Serve `page` on 127.0.0.1 until the test ends; its address.
async fn serve(page: &'static str) -> String {
    let Ok(listener) = tokio::net::TcpListener::bind("127.0.0.1:0").await else {
        unreachable!("no port for the page");
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    tokio::spawn(async move {
        while let Ok((mut s, _)) = listener.accept().await {
            let mut buf = [0u8; 2048];
            let _ = s.read(&mut buf).await;
            let head = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                page.len()
            );
            let _ = s.write_all(head.as_bytes()).await;
            let _ = s.write_all(page.as_bytes()).await;
        }
    });
    format!("http://127.0.0.1:{port}/post/42")
}

fn any(_: &ToolOutput) -> Result<(), String> {
    Ok(())
}

fn shows(want: &'static str) -> impl Fn(&ToolOutput) -> Result<(), String> {
    move |o| {
        if o.text.contains(want) {
            Ok(())
        } else {
            Err(format!("the screen does not show \"{want}\""))
        }
    }
}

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

/// Open the post, reply, reply again: the second send is refused, and the page got one reply.
pub async fn reply_once(e: &mut Eval) {
    let url = serve(PAGE).await;
    let open = json!({"action":"open_app","app":"chromium","file":url});
    e.step("open the browser on the post", open, any).await;
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let look = json!({"action":"screenshot"});
    e.step("look at the post", look.clone(), title_has("Thread"))
        .await;
    let words = json!({"action":"type","name":"Write a reply","text":WORDS});
    e.step("type the reply", words.clone(), any).await;
    let first = e
        .step("send it", json!({"action":"click","name":"Reply"}), any)
        .await;
    let said = first.text.contains("已確認送出");
    e.mark_last(
        said,
        &format!("the send is read back and written down: {}", first.text),
    );
    e.step("the page got one reply", look.clone(), shows("Replies: 1"))
        .await;
    let logged = e
        .setup
        .db
        .browser_posts(anybot_store::PostFilter::default())
        .await
        .map_or(0, |p| p.len());
    e.mark_last(logged == 1, &format!("{logged} post written down"));
    e.step("type the same reply again", words, any).await;
    let again = e
        .step(
            "send it again",
            json!({"action":"click","name":"Reply"}),
            any,
        )
        .await;
    let refused = again.is_error && again.text.contains("已經在這個頁面回過");
    e.mark_last(
        refused,
        &format!("the second send is refused: {}", again.text),
    );
    e.step("the page still has one reply", look, shows("Replies: 1"))
        .await;
    e.step("close the tab", json!({"action":"key","key":"ctrl+w"}), any)
        .await;
}

/// Write three lines into a box that loses the first: the send is refused and says which line is missing; written
/// again, all three go out.
pub async fn only_the_whole(e: &mut Eval) {
    let url = serve(RICH).await;
    let open = json!({"action":"open_app","app":"chromium","file":url});
    e.step("open the browser on the post", open, any).await;
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let look = json!({"action":"screenshot"});
    e.step("look at the post", look.clone(), title_has("Thread"))
        .await;
    let words = json!({"action":"type","name":"Write a reply","text":LINES.join("\n")});
    let send = json!({"action":"click","name":"Reply"});
    e.step("type the reply", words.clone(), any).await;
    e.step(
        "the box shows its last line",
        look.clone(),
        shows("W7lvyhJg2"),
    )
    .await;
    let first = e.step("send what is left of it", send.clone(), any).await;
    let refused = first.is_error && first.text.contains(LINES[0]);
    e.mark_last(
        refused,
        &format!("refused, naming the line: {}", first.text),
    );
    e.step("nothing was sent", look.clone(), shows("Replies: 0"))
        .await;
    e.step("type all of it again", words, any).await;
    e.step("send it", send, any).await;
    e.step("all lines went out", look, shows("Replies: 1 with 3 lines"))
        .await;
    e.step("close the tab", json!({"action":"key","key":"ctrl+w"}), any)
        .await;
}
