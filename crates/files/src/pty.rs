//! A virtual terminal (pty) with a 120 x 40 screen for programs that need a person.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};

use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use tokio::sync::watch;

const COLS: u16 = 120;
const ROWS: u16 = 40;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The terminal a command runs in.
pub struct Pty {
    screen: Arc<Mutex<vt100::Parser>>,
    writer: Mutex<Box<dyn Write + Send>>,
    // keeps the terminal open for as long as the command lives
    _master: Mutex<Box<dyn MasterPty + Send>>,
}

/// A started terminal command.
pub struct Started {
    pub pty: Pty,
    /// Process group (the command leads its own session).
    pub pgid: i32,
    pub exit: watch::Receiver<Option<i32>>,
}

impl Pty {
    /// What the screen shows now, without trailing blanks.
    pub fn screen_text(&self) -> String {
        let text = lock(&self.screen).screen().contents();
        text.lines()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n")
            .trim_end()
            .to_owned()
    }

    /// Send `bytes` as if typed.
    pub fn send(&self, bytes: &[u8]) -> std::io::Result<()> {
        let mut w = lock(&self.writer);
        w.write_all(bytes)?;
        w.flush()
    }
}

/// Start `argv` in a terminal, in `work`, with `strip` taken out of the
/// environment and `env` added.
pub fn spawn(
    argv: &[String],
    work: &Path,
    strip: &[String],
    env: &[(String, String)],
) -> Result<Started, String> {
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: ROWS,
            cols: COLS,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| e.to_string())?;
    let (program, args) = argv.split_first().ok_or("no command")?;
    let mut cmd = CommandBuilder::new(program);
    cmd.args(args);
    cmd.cwd(work);
    for name in strip {
        cmd.env_remove(name);
    }
    cmd.env("TERM", "xterm-256color");
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    drop(pair.slave);
    let pgid = child
        .process_id()
        .and_then(|p| i32::try_from(p).ok())
        .unwrap_or(0);
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
    let screen = Arc::new(Mutex::new(vt100::Parser::new(ROWS, COLS, 0)));
    let feed = screen.clone();
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            lock(&feed).process(&buf[..n]);
        }
    });
    let (tx, exit) = watch::channel(None);
    std::thread::spawn(move || {
        let code = child
            .wait()
            .map_or(-1, |s| i32::try_from(s.exit_code()).unwrap_or(-1));
        // let the reader take in the last of the output
        std::thread::sleep(std::time::Duration::from_millis(100));
        tx.send_replace(Some(code));
    });
    Ok(Started {
        pty: Pty {
            screen,
            writer: Mutex::new(writer),
            _master: Mutex::new(pair.master),
        },
        pgid,
        exit,
    })
}

#[cfg(test)]
#[path = "pty_tests.rs"]
mod tests;
