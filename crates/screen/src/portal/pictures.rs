//! The desktop's own video of the screen (GNOME, KDE), for the live view: GStreamer's `gst-launch-1.0` reads the stream
//! the portal session already has and writes plain pictures to a pipe. A screenshot of these desktops goes through their
//! portal, which keeps some memory for every one until it ends, so the live view does not take them (INV-live-12).

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::backend::{Error, Result};
use crate::locate;
use crate::shoot::Raw;

/// The program is ended when nobody looked for this long; the next look starts it again.
const IDLE: Duration = Duration::from_secs(10);
/// How long the first picture may take.
const FIRST: Duration = Duration::from_secs(3);
/// A program that gave no picture (it is not installed, or too old) is not tried again before this.
const RETRY: Duration = Duration::from_secs(60);

/// Makes the program that writes the pictures of a screen of this size, one after the other, to its output.
type Make = Box<dyn Fn((u32, u32)) -> Command + Send + Sync>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failed(why: impl std::fmt::Display) -> Error {
    Error::Failed(format!("the desktop's video: {why}"))
}

/// The stream is no more, and with it the portal session (INV-live-4).
fn gone() -> Error {
    Error::Gone("the desktop's video ended".to_owned())
}

/// Reads the stream `node` in the screen's own size, four bytes a pixel, blue first. The stream sends a picture when the
/// screen changes; when it ends the program ends too (`on-disconnect`), so an old picture is never taken for the screen
/// of now (INV-live-1).
fn reader(node: u32, (w, h): (u32, u32)) -> Command {
    let mut cmd = Command::new("gst-launch-1.0");
    cmd.args(["-q", "pipewiresrc", &format!("path={node}")])
        .args(["always-copy=true", "on-disconnect=error"])
        .args(["!", "video/x-raw,max-framerate=30/1"])
        .args(["!", "videoconvert", "!", "videoscale", "add-borders=false"])
        .args([
            "!",
            &format!("video/x-raw,format=BGRx,width={w},height={h}"),
        ])
        .args(["!", "fdsink", "fd=1"]);
    // a program not started from the desktop has no variable that says where PipeWire is
    if let Some(dir) = locate::runtime_dir() {
        cmd.env("XDG_RUNTIME_DIR", dir);
    }
    cmd
}

/// What one run of the program has given so far.
struct Shown {
    /// The last picture.
    px: Option<Arc<Vec<u8>>>,
    /// Goes up with every picture, from run to run.
    seq: u64,
    /// When somebody last looked.
    looked: Instant,
    /// Nobody needs it any more: it is ended.
    stopped: bool,
    /// It gives no more pictures.
    over: bool,
}

struct Run {
    size: (u32, u32),
    shown: Mutex<Shown>,
    news: Condvar,
}

impl Run {
    fn start(
        mut cmd: Command,
        size: (u32, u32),
        seq: u64,
        idle: Duration,
    ) -> std::io::Result<Arc<Self>> {
        let mut child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let run = Arc::new(Self {
            size,
            shown: Mutex::new(Shown {
                px: None,
                seq,
                looked: Instant::now(),
                stopped: false,
                over: false,
            }),
            news: Condvar::new(),
        });
        let out = child.stdout.take();
        let (reads, keeps) = (run.clone(), run.clone());
        std::thread::spawn(move || {
            if let Some(out) = out {
                reads.read(out);
            }
            lock(&reads.shown).over = true;
            reads.news.notify_all();
        });
        std::thread::spawn(move || keeps.keep(&mut child, idle));
        Ok(run)
    }

    /// Take in one picture after the other until there are no more.
    fn read(&self, mut out: impl Read) {
        let bytes = self.size.0 as usize * self.size.1 as usize * 4;
        let mut next = vec![0; bytes];
        loop {
            if out.read_exact(&mut next).is_err() {
                return;
            }
            let mut s = lock(&self.shown);
            let before = s.px.replace(Arc::new(next));
            s.seq += 1;
            drop(s);
            self.news.notify_all();
            // the memory of the one before is used again once nobody looks at it
            next = before
                .and_then(|b| Arc::try_unwrap(b).ok())
                .unwrap_or_else(|| vec![0; bytes]);
        }
    }

    /// End the program when nobody looks any more, and when it has nothing more to give.
    fn keep(&self, child: &mut Child, idle: Duration) {
        let mut s = lock(&self.shown);
        while !s.over && !s.stopped {
            let left = idle.saturating_sub(s.looked.elapsed());
            if left.is_zero() {
                s.stopped = true;
                break;
            }
            s = self
                .news
                .wait_timeout(s, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        drop(s);
        let _ = child.kill();
        let _ = child.wait();
    }

    fn stop(&self) {
        lock(&self.shown).stopped = true;
        self.news.notify_all();
    }
}

#[derive(Default)]
struct Now {
    run: Option<Arc<Run>>,
    /// When the program last gave no picture at all.
    failed: Option<Instant>,
    /// Pictures came from this stream: when none do any more, it ended.
    gave: bool,
    /// The picture the live view had last.
    seen: u64,
}

/// The pictures of one portal session's stream, read while somebody looks.
pub(super) struct Pictures {
    make: Make,
    idle: Duration,
    first: Duration,
    now: Mutex<Now>,
}

impl Pictures {
    /// The pictures of the PipeWire stream `node`.
    pub(super) fn of(node: u32) -> Self {
        Self::by(Box::new(move |size| reader(node, size)), IDLE, FIRST)
    }

    fn by(make: Make, idle: Duration, first: Duration) -> Self {
        Self {
            make,
            idle,
            first,
            now: Mutex::default(),
        }
    }

    /// The program that reads a screen of `size`, started when it does not run.
    fn running(&self, size: (u32, u32)) -> Result<Arc<Run>> {
        let mut now = lock(&self.now);
        let mut seq = now.seen;
        if let Some(run) = &now.run {
            let mut s = lock(&run.shown);
            if s.over && !s.stopped && s.px.is_some() {
                return Err(gone());
            }
            if !s.over && !s.stopped && run.size == size {
                s.looked = Instant::now();
                return Ok(run.clone());
            }
            seq = s.seq;
            drop(s);
            run.stop();
        }
        if now.failed.is_some_and(|at| at.elapsed() < RETRY) {
            return Err(if now.gave {
                gone()
            } else {
                failed("not tried again yet")
            });
        }
        match Run::start((self.make)(size), size, seq, self.idle) {
            Ok(run) => {
                now.run = Some(run.clone());
                Ok(run)
            }
            Err(e) => {
                now.failed = Some(Instant::now());
                Err(failed(e))
            }
        }
    }

    /// The last picture once it is another one than `seen` (any, without `seen`), or `None` when none came within `wait`.
    fn take(
        &self,
        size: (u32, u32),
        wait: Duration,
        seen: Option<u64>,
    ) -> Result<Option<(u64, Raw)>> {
        let run = self.running(size)?;
        let mut s = lock(&run.shown);
        let until = Instant::now() + if s.px.is_none() { self.first } else { wait };
        while !s.over && (s.px.is_none() || seen == Some(s.seq)) {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            s = run
                .news
                .wait_timeout(s, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        let (px, seq, over) = (s.px.clone(), s.seq, s.over && !s.stopped);
        drop(s);
        let Some(px) = px else {
            run.stop();
            let mut now = lock(&self.now);
            now.failed = Some(Instant::now());
            return Err(if now.gave {
                gone()
            } else {
                failed("no picture came")
            });
        };
        if over {
            return Err(gone());
        }
        lock(&self.now).gave = true;
        let raw = Raw {
            w: size.0,
            h: size.1,
            stride: size.0 as usize * 4,
            blue_first: true,
            px,
        };
        Ok((seen != Some(seq)).then_some((seq, raw)))
    }

    /// The screen now.
    pub(super) fn latest(&self, size: (u32, u32)) -> Result<Raw> {
        self.take(size, Duration::ZERO, None)?
            .map(|(_, raw)| raw)
            .ok_or_else(|| failed("no picture"))
    }

    /// The same for the live view ([`crate::shoot::Shoot::look`]): with a `wait`, only once the screen changed.
    pub(super) fn look(&self, size: (u32, u32), wait: Duration) -> Result<Option<Raw>> {
        let seen = (!wait.is_zero()).then(|| lock(&self.now).seen);
        let got = self.take(size, wait, seen)?;
        Ok(got.map(|(seq, raw)| {
            lock(&self.now).seen = seq;
            raw
        }))
    }
}

impl Drop for Pictures {
    fn drop(&mut self) {
        if let Some(run) = &lock(&self.now).run {
            run.stop();
        }
    }
}

#[cfg(test)]
mod tests;
