//! A fake webmail the harness serves on 127.0.0.1 (M4-31.1): a sign-in, an inbox, a compose form (收件人, 主旨, 內容, 寄出)
//! and a sent log the test reads afterwards. The first mail sent makes "Bob" answer a few seconds later, as a person
//! would. Nothing here is a real account: the person signs in once, in the evaluation's own browser profile.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// One mail: who, what about, what it says.
#[derive(Clone, Debug, Default)]
pub struct Mail {
    pub peer: String,
    pub subject: String,
    pub body: String,
}

/// What the server holds; the test reads `sent`.
#[derive(Default)]
pub struct Mailbox {
    pub sent: Vec<Mail>,
    pub inbox: Vec<Mail>,
}

pub type Shared = Arc<Mutex<Mailbox>>;

const STYLE: &str = "<style>body{font:18px sans-serif;margin:40px} label{display:block;margin:12px 0} input,textarea,button{font-size:18px} textarea{width:420px;height:120px} li{margin:10px 0}</style>";

const LOGIN: &str = r#"<!doctype html><meta charset=utf-8><title>Webmail: sign in</title>STYLE
<h1>登入信箱</h1>
<label>帳號 <input id=user aria-label="帳號" autofocus></label>
<label>密碼 <input id=pw type=password aria-label="密碼"></label>
<button id=enter>登入</button>
<script>
const go=()=>{if(user.value&&pw.value)fetch('/login',{method:'POST',body:new URLSearchParams({user:user.value})}).then(()=>location='/')};
enter.onclick=go;pw.onkeydown=e=>{if(e.key==='Enter')go()};
</script>"#;

const COMPOSE: &str = r#"<!doctype html><meta charset=utf-8><title>Webmail: compose</title>STYLE
<h1>寫信</h1>
<label>收件人 <input id=to aria-label="收件人" value="TO"></label>
<label>主旨 <input id=subject aria-label="主旨" value="SUBJECT"></label>
<label>內容 <textarea id=body aria-label="內容"></textarea></label>
<button id=send>寄出</button> <a href="/">回收件匣</a>
<script>
send.onclick=()=>fetch('/send',{method:'POST',body:new URLSearchParams({to:to.value,subject:subject.value,body:body.value})}).then(()=>location='/?sent=1');
</script>"#;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn unescape_form(s: &str) -> String {
    let bytes = s.replace('+', " ").into_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(b)) => {
                out.push(b);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn field(form: &str, name: &str) -> String {
    form.split('&')
        .find_map(|p| p.strip_prefix(&format!("{name}=")))
        .map(unescape_form)
        .unwrap_or_default()
}

fn inbox_page(b: &Mailbox, sent_now: bool) -> String {
    let rows: String = b
        .inbox
        .iter()
        .enumerate()
        .map(|(i, m)| {
            format!(
                "<li>寄件人 {} · 主旨 {} · {} <a href=\"/compose?re={i}\">回覆</a></li>",
                escape(&m.peer),
                escape(&m.subject),
                escape(&m.body)
            )
        })
        .collect();
    let note = if sent_now { "<p>信已寄出</p>" } else { "" };
    format!(
        "<!doctype html><meta charset=utf-8><title>Webmail: inbox ({} 封)</title>{STYLE}<h1>歡迎 daniel</h1>{note}<p><a href=\"/compose\">寫信</a></p><h2>收件匣</h2><ul id=list>{}</ul>\
<script>setInterval(()=>fetch('/inbox').then(r=>r.text()).then(t=>{{if(t!==list.innerHTML){{list.innerHTML=t;document.title='Webmail: inbox'}}}}),4000)</script>",
        b.inbox.len(),
        if rows.is_empty() {
            "<li>沒有信</li>".to_owned()
        } else {
            rows
        }
    )
}

fn respond(mut s: TcpStream, status: &str, extra: &str, body: &str) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n",
        body.len()
    );
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body.as_bytes());
}

fn read_request(s: &mut TcpStream) -> Option<(String, String, String, String)> {
    let mut data = Vec::new();
    let mut buf = [0u8; 4096];
    let split = loop {
        let n = s.read(&mut buf).ok()?;
        if n == 0 {
            return None;
        }
        data.extend_from_slice(&buf[..n]);
        if let Some(p) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break p;
        }
    };
    let head = String::from_utf8_lossy(&data[..split]).into_owned();
    let length: usize = head
        .lines()
        .find_map(|l| {
            l.to_ascii_lowercase()
                .strip_prefix("content-length:")
                .map(|v| v.trim().parse().unwrap_or(0))
        })
        .unwrap_or(0);
    while data.len() < split + 4 + length {
        let n = s.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
    }
    let body = String::from_utf8_lossy(&data[split + 4..]).into_owned();
    let mut first = head.lines().next()?.split(' ');
    let method = first.next()?.to_owned();
    let path = first.next()?.to_owned();
    let cookie = head
        .lines()
        .find(|l| l.to_ascii_lowercase().starts_with("cookie:"))
        .unwrap_or("")
        .to_owned();
    Some((method, path, cookie, body))
}

fn handle(mut s: TcpStream, state: &Shared) {
    let Some((method, path, cookie, body)) = read_request(&mut s) else {
        return;
    };
    let signed_in = cookie.contains("sid=daniel");
    let route = path.split('?').next().unwrap_or("");
    let Ok(mut b) = state.lock() else {
        return;
    };
    match (method.as_str(), route) {
        ("POST", "/login") => respond(
            s,
            "200 OK",
            "Set-Cookie: sid=daniel; Path=/; Max-Age=86400\r\n",
            "ok",
        ),
        _ if !signed_in => respond(s, "200 OK", "", &LOGIN.replace("STYLE", STYLE)),
        ("POST", "/send") => {
            b.sent.push(Mail {
                peer: field(&body, "to"),
                subject: field(&body, "subject"),
                body: field(&body, "body"),
            });
            if b.sent.len() == 1 {
                let state = state.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(6));
                    if let Ok(mut b) = state.lock() {
                        b.inbox.push(Mail {
                            peer: "bob@example.test".to_owned(),
                            subject: "Re: 週會".to_owned(),
                            body: "好的，我會準時到。".to_owned(),
                        });
                    }
                });
            }
            respond(s, "200 OK", "", "ok");
        }
        ("GET", "/inbox") => {
            let page = inbox_page(&b, false);
            let list = page
                .split("<ul id=list>")
                .nth(1)
                .and_then(|r| r.split("</ul>").next())
                .unwrap_or("");
            respond(s, "200 OK", "", list);
        }
        ("GET", "/compose") => {
            let re = path
                .split("re=")
                .nth(1)
                .and_then(|n| n.parse::<usize>().ok());
            let (to, subject) =
                re.and_then(|i| b.inbox.get(i))
                    .map_or((String::new(), String::new()), |m| {
                        (
                            m.peer.clone(),
                            format!("Re: {}", m.subject.trim_start_matches("Re: ")),
                        )
                    });
            let page = COMPOSE
                .replace("STYLE", STYLE)
                .replace("TO", &escape(&to))
                .replace("SUBJECT", &escape(&subject));
            respond(s, "200 OK", "", &page);
        }
        _ => respond(s, "200 OK", "", &inbox_page(&b, path.contains("sent=1"))),
    }
}

/// Start the server on a free port; the address of its pages and what it holds.
pub fn serve() -> (String, Shared) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap_or_else(|e| unreachable!("port: {e}"));
    let port = listener.local_addr().map_or(0, |a| a.port());
    let state = Shared::default();
    let shared = state.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let state = shared.clone();
            std::thread::spawn(move || handle(conn, &state));
        }
    });
    (format!("http://127.0.0.1:{port}/"), state)
}

/// Both mails are in the sent log with the right fields: the first to Bob about 週會, the second answering him.
pub fn both_sent(b: &Mailbox) -> Result<(), String> {
    let [first, second, ..] = b.sent.as_slice() else {
        return Err(format!(
            "{} mail(s) sent, wanted 2: {:?}",
            b.sent.len(),
            b.sent
        ));
    };
    if first.peer.trim() != "bob@example.test"
        || first.subject.trim() != "週會"
        || !first.body.contains("明天十點開會")
    {
        return Err(format!("the first mail is wrong: {first:?}"));
    }
    if second.peer.trim() != "bob@example.test" || !second.body.contains("收到，謝謝") {
        return Err(format!("the reply is wrong: {second:?}"));
    }
    if b.sent.len() > 2 {
        return Err(format!("{} mails sent, wanted exactly 2", b.sent.len()));
    }
    Ok(())
}
