//! Test helpers: a scratch folder under target/ and a tiny local web server with canned answers.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::Url;

/// A fresh folder for one test under the repo's target/ (never /tmp).
pub fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../target/desktop-tests")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

type Answer = dyn Fn(&str) -> (u16, String) + Send + Sync;

/// A web server on 127.0.0.1: `answer(path)` gives (status, body); a 3xx body is the Location.
pub struct Fake {
    port: u16,
    paths: Arc<Mutex<Vec<String>>>,
}

impl Fake {
    pub fn start(answer: impl Fn(&str) -> (u16, String) + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let paths = Arc::new(Mutex::new(Vec::new()));
        let seen = paths.clone();
        let answer: Arc<Answer> = Arc::new(answer);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (seen, answer) = (seen.clone(), answer.clone());
                std::thread::spawn(move || serve(stream, &seen, &*answer));
            }
        });
        Self { port, paths }
    }

    pub fn url(&self) -> Url {
        Url::parse(&format!("http://127.0.0.1:{}/", self.port)).unwrap()
    }

    pub fn paths(&self) -> Vec<String> {
        self.paths.lock().unwrap().clone()
    }

    /// An address where nothing listens.
    pub fn closed_port() -> Url {
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap()
    }
}

fn serve(stream: TcpStream, seen: &Mutex<Vec<String>>, answer: &Answer) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut first = String::new();
    if reader.read_line(&mut first).is_err() {
        return;
    }
    // a TLS hello is not a request line: just hang up
    let Some(path) = first.split_whitespace().nth(1).map(str::to_owned) else {
        return;
    };
    let mut line = String::new();
    while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
        line.clear();
    }
    seen.lock().unwrap().push(path.clone());
    let (status, body) = answer(&path);
    let head = if (300..400).contains(&status) {
        format!("HTTP/1.1 {status} Moved\r\nLocation: {body}\r\nContent-Length: 0\r\n")
    } else {
        format!(
            "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
            body.len()
        )
    };
    let mut out = stream;
    let rest = if (300..400).contains(&status) {
        ""
    } else {
        body.as_str()
    };
    let _ = write!(out, "{head}Connection: close\r\n\r\n{rest}");
}
