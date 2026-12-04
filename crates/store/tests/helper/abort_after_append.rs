//! Test helper: append one event, print its seq, then wait to be killed
//! (SIGKILL: no cleanup, and unlike abort no core dump or crash notice).

use std::io::Write;
use std::path::PathBuf;

use anybot_store::{Db, NewEvent};

fn main() {
    let Some(dir) = std::env::args_os().nth(1).map(PathBuf::from) else {
        std::process::exit(2);
    };
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().build() else {
        std::process::exit(3);
    };
    let seq = rt.block_on(async {
        let db = Db::open(&dir).ok()?;
        db.append(NewEvent::new("test", "test", "{\"text\":\"hello\"}"))
            .await
            .ok()
    });
    let Some(seq) = seq else {
        std::process::exit(4);
    };
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{seq}");
    let _ = out.flush();
    loop {
        std::thread::park();
    }
}
