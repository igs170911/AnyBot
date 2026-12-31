//! Driving a GNOME or KDE Wayland desktop through the xdg-desktop-portal
//! RemoteDesktop session: the desktop asks the user once ("Allow"), and the
//! pointer and keys are then sent as the desktop's own remote control.

mod clip;
mod front;
#[cfg(test)]
pub(crate) mod peer;
mod pictures;
mod session;
mod sharing;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde_json::json;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::backend::{App, Error, NotReady, Result};
use crate::frame::Frame;
use crate::input::{Button, Clipboard, Input, NOTCH, Turn};
use crate::keys::{ALT, CTRL, SHIFT, SUPER, keysym_of_char};
use crate::shoot::{Raw, Shoot};

/// The file next to the driver that keeps the desktop's "remember this" token, so the user allows once.
pub const TOKEN_FILE: &str = "portal-restore-token";
/// How long the user has to answer the desktop's permission window.
const ANSWER: Duration = Duration::from_secs(120);
/// The Linux button codes the portal takes (`BTN_LEFT`, `BTN_RIGHT`).
const BTN_LEFT: i32 = 0x110;
const BTN_RIGHT: i32 = 0x111;
const BTN_MIDDLE: i32 = 0x112;
/// Milliseconds between the steps of a click, a drag and between typed characters.
const STEP: u64 = 8;
const TYPE_GAP: u64 = 4;
/// How far apart the live view's screenshots are when the desktop's video cannot be read: the desktop's portal keeps
/// about a third of a megabyte for each one until it ends.
const SHOTS_APART: Duration = Duration::from_secs(2);

/// One thing sent to the portal, in order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Op {
    /// The pointer to a point of the stream.
    Move(f64, f64),
    /// A button down (`true`) or up.
    Button(i32, bool),
    /// The wheel, in notches; negative is up.
    Scroll(i32),
    /// The horizontal wheel, in notches; negative is left.
    ScrollHorizontal(i32),
    /// The touchpad, in the units of a Wayland pointer ([`Turn::on_the_wire`]): across and down.
    Pan(f64, f64),
    /// A keysym down (`true`) or up.
    Key(i32, bool),
    /// A pause, in milliseconds.
    Wait(u64),
}

/// Where to say how a job went.
type Answer<T> = std::sync::mpsc::Sender<Result<T>>;

/// What the session's thread is asked to do.
pub(crate) enum Job {
    /// One batch of steps.
    Play(Vec<Op>, Answer<()>),
    /// Put this text on the clipboard.
    Copy(String, Answer<()>),
    /// The clipboard's text, if there is any.
    Copied(Answer<Option<String>>),
    /// How often our text has been taken from the clipboard.
    Taken(Answer<Option<u64>>),
}

/// The stream the pointer is placed on, as the portal reported it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Started {
    /// The size of the stream in the desktop's own coordinates, when said.
    pub size: Option<(i32, i32)>,
    /// Its PipeWire node.
    pub node: u32,
    /// The desktop has a clipboard to give and the answer did not let us have it.
    pub partly: bool,
}

/// A started RemoteDesktop session, spoken to on its own thread.
pub struct Portal {
    jobs: UnboundedSender<Job>,
    stream: Option<(i32, i32)>,
    screen: Mutex<(i32, i32)>,
    pictures: pictures::Pictures,
    /// Where the answer is kept, when it lets us do only a part.
    partly: Option<PathBuf>,
}

fn failed(why: impl std::fmt::Display) -> Error {
    Error::Failed(format!("portal: {why}"))
}

/// The session ended (the desktop's portal stopped, or somebody ended the sharing): this one never works again, the next
/// one is started with the remembered answer (INV-live-4).
fn gone(why: impl std::fmt::Display) -> Error {
    Error::Gone(format!("portal: {why}"))
}

/// Start a session on the desktop's portal, asking the user the first time (the token in `token`, when
/// given, lets a later start skip the question). Blocks until the user answers.
pub fn probe(token: Option<PathBuf>) -> std::result::Result<Portal, NotReady> {
    let (jobs, queue) = unbounded_channel();
    let (ready, answer) = std::sync::mpsc::sync_channel(1);
    let kept = token.clone();
    std::thread::Builder::new()
        .name("portal-input".to_owned())
        .spawn(move || session::run(token, &ready, queue))
        .map_err(|e| NotReady::with("portal_failed", json!({"why": e.to_string()})))?;
    match answer.recv_timeout(ANSWER) {
        Ok(Ok(started)) => Ok(Portal {
            jobs,
            stream: started.size,
            screen: Mutex::new((0, 0)),
            pictures: pictures::Pictures::of(started.node),
            partly: kept.filter(|_| started.partly),
        }),
        Ok(Err(why)) => Err(why),
        Err(RecvTimeoutError::Timeout) => Err(NotReady::new("portal_no_answer")),
        Err(RecvTimeoutError::Disconnected) => Err(NotReady::with(
            "portal_failed",
            json!({"why": "the portal thread stopped"}),
        )),
    }
}

/// A point of the screen's pixels in the stream's coordinates (a scaled desktop has fewer of them).
pub(crate) fn to_stream(
    at: (i32, i32),
    screen: (i32, i32),
    stream: Option<(i32, i32)>,
) -> (f64, f64) {
    let (x, y) = (f64::from(at.0), f64::from(at.1));
    match stream {
        Some((sw, sh)) if screen.0 > 0 && screen.1 > 0 && sw > 0 && sh > 0 => (
            x * f64::from(sw) / f64::from(screen.0),
            y * f64::from(sh) / f64::from(screen.1),
        ),
        _ => (x, y),
    }
}

/// The keysyms of the modifier keys in `mods`, in the order they go down.
pub(crate) fn modifier_syms(mods: u32) -> Vec<i32> {
    [
        (SHIFT, 0xffe1),
        (CTRL, 0xffe3),
        (ALT, 0xffe9),
        (SUPER, 0xffeb),
    ]
    .into_iter()
    .filter(|(bit, _)| mods & bit != 0)
    .map(|(_, sym)| sym)
    .collect()
}

/// `inner` with the modifier keys held around it (let go in the other order).
pub(crate) fn held(mods: u32, inner: Vec<Op>) -> Vec<Op> {
    let syms = modifier_syms(mods);
    let mut ops: Vec<Op> = syms.iter().map(|s| Op::Key(*s, true)).collect();
    ops.extend(inner);
    ops.extend(syms.iter().rev().map(|s| Op::Key(*s, false)));
    ops
}

/// A keysym as the portal takes it (keysyms all fit; one that does not is sent as nothing).
fn sym(keysym: u32) -> i32 {
    i32::try_from(keysym).unwrap_or(0)
}

/// Text as one press of a keysym per character (`\n` is Return and `\t` is Tab).
pub(crate) fn text_ops(text: &str) -> Vec<Op> {
    text.chars()
        .flat_map(|c| {
            let s = sym(keysym_of_char(c));
            [Op::Key(s, true), Op::Key(s, false), Op::Wait(TYPE_GAP)]
        })
        .collect()
}

/// The steps of the person's wheel or touchpad at a point: no rest between, the pointer is already there.
pub(crate) fn turn_ops(to: Op, turn: Turn) -> Vec<Op> {
    let mut ops = vec![to];
    if turn.fine {
        let (across, down) = turn.on_the_wire();
        ops.push(Op::Pan(across, down));
        return ops;
    }
    let (across, down) = (turn.dx / NOTCH, turn.dy / NOTCH);
    ops.extend((down != 0).then_some(Op::Scroll(down)));
    ops.extend((across != 0).then_some(Op::ScrollHorizontal(across)));
    ops
}

fn button_code(button: Button) -> i32 {
    match button {
        Button::Left => BTN_LEFT,
        Button::Middle => BTN_MIDDLE,
        Button::Right => BTN_RIGHT,
    }
}

/// The steps of pressing from one point to another (the steps between are what a desktop sees as a drag).
pub(crate) fn drag_ops(from: (f64, f64), to: (f64, f64)) -> Vec<Op> {
    let mut ops = vec![
        Op::Move(from.0, from.1),
        Op::Wait(STEP),
        Op::Button(BTN_LEFT, true),
    ];
    for i in 1..=8 {
        let k = f64::from(i) / 8.0;
        ops.push(Op::Wait(STEP));
        ops.push(Op::Move(
            from.0 + (to.0 - from.0) * k,
            from.1 + (to.1 - from.1) * k,
        ));
    }
    ops.extend([Op::Wait(STEP), Op::Button(BTN_LEFT, false)]);
    ops
}

impl Portal {
    fn point(&self, at: (i32, i32)) -> (f64, f64) {
        let screen = *self.screen.lock().unwrap_or_else(PoisonError::into_inner);
        to_stream(at, screen, self.stream)
    }

    fn move_to(&self, at: (i32, i32)) -> Op {
        let (x, y) = self.point(at);
        Op::Move(x, y)
    }

    /// Have the session's thread do `job` and wait for how it went.
    fn ask<T>(&self, job: impl FnOnce(Answer<T>) -> Job) -> Result<T> {
        let (tx, rx) = std::sync::mpsc::channel();
        let ended = "the session has ended";
        self.jobs.send(job(tx)).map_err(|_| gone(ended))?;
        rx.recv().map_err(|_| gone(ended))?
    }

    /// Send the steps and wait until the portal has taken them all.
    fn send(&self, ops: Vec<Op>) -> Result<()> {
        self.ask(|answer| Job::Play(ops, answer))
    }

    /// What the live view is told when no picture came: that the session is over, when it is (INV-live-4).
    fn or_over(&self, why: Error) -> Error {
        match why {
            Error::Failed(_) => self.send(Vec::new()).err().unwrap_or(why),
            other => other,
        }
    }

    /// The size the live view's pictures are read in: the screen's, once the driver told it.
    fn size(&self) -> Result<(u32, u32)> {
        if self.jobs.is_closed() {
            return Err(gone("the session has ended"));
        }
        let (w, h) = *self.screen.lock().unwrap_or_else(PoisonError::into_inner);
        match (u32::try_from(w), u32::try_from(h)) {
            (Ok(w), Ok(h)) if w > 0 && h > 0 => Ok((w, h)),
            _ => Err(failed("the size of the screen is not known yet")),
        }
    }
}

/// The live view reads the video of the session, so that no screenshot is taken for it.
impl Shoot for Portal {
    fn name(&self) -> &'static str {
        "portal"
    }

    fn shoot(&self) -> Result<Frame> {
        let raw = self.size().and_then(|size| self.pictures.latest(size));
        raw.map_err(|e| self.or_over(e))?
            .frame()
            .ok_or_else(|| failed("a picture cut short"))
    }

    fn look(&self, wait: Duration) -> Result<Option<Raw>> {
        let got = self.size().and_then(|size| self.pictures.look(size, wait));
        got.map_err(|e| self.or_over(e))
    }

    fn apart(&self) -> Duration {
        SHOTS_APART
    }
}

impl Clipboard for Portal {
    fn read(&self) -> Result<Option<String>> {
        self.ask(Job::Copied)
    }

    fn write(&self, text: &str) -> Result<()> {
        self.ask(|answer| Job::Copy(text.to_owned(), answer))
    }

    fn taken(&self) -> Option<u64> {
        self.ask(Job::Taken).ok().flatten()
    }
}

impl Input for Portal {
    fn name(&self) -> &'static str {
        "portal"
    }

    fn ask_anew(&self) {
        if let Some(token) = &self.partly {
            session::keep_answer(token, None);
        }
    }

    fn set_screen(&self, w: i32, h: i32) {
        *self.screen.lock().unwrap_or_else(PoisonError::into_inner) = (w, h);
    }

    fn click(&self, at: (i32, i32), button: Button, count: u8, mods: u32) -> Result<()> {
        let b = button_code(button);
        let mut presses = Vec::new();
        for _ in 0..count.max(1) {
            presses.extend([Op::Button(b, true), Op::Button(b, false), Op::Wait(STEP)]);
        }
        let mut ops = vec![self.move_to(at), Op::Wait(STEP)];
        ops.extend(held(mods, presses));
        self.send(ops)
    }

    fn type_text(&self, text: &str) -> Result<()> {
        self.send(text_ops(text))
    }

    fn key(&self, mods: u32, keysym: u32) -> Result<()> {
        let s = sym(keysym);
        self.send(held(mods, vec![Op::Key(s, true), Op::Key(s, false)]))
    }

    fn scroll(&self, at: (i32, i32), lines: i32) -> Result<()> {
        self.send(vec![self.move_to(at), Op::Wait(STEP), Op::Scroll(lines)])
    }

    fn scroll_horizontal(&self, at: (i32, i32), lines: i32) -> Result<()> {
        self.send(vec![
            self.move_to(at),
            Op::Wait(STEP),
            Op::ScrollHorizontal(lines),
        ])
    }

    fn pointer(&self, at: (i32, i32), press: Option<(Button, bool)>, mods: u32) -> Result<()> {
        let mut ops = vec![self.move_to(at)];
        if let Some((button, down)) = press {
            ops.push(Op::Wait(STEP));
            ops.extend(held(mods, vec![Op::Button(button_code(button), down)]));
        }
        self.send(ops)
    }

    fn wheel(&self, at: (i32, i32), turn: Turn, _mods: u32) -> Result<()> {
        self.send(turn_ops(self.move_to(at), turn))
    }

    fn holds(&self, keysym: u32) -> bool {
        (0xff00..=0xffff).contains(&keysym)
    }

    fn hold(&self, keysym: u32, down: bool) -> Result<()> {
        self.send(vec![Op::Key(sym(keysym), down)])
    }

    fn drag(&self, from: (i32, i32), to: (i32, i32)) -> Result<()> {
        self.send(drag_ops(self.point(from), self.point(to)))
    }

    /// A letter the desktop's keyboard has no key for is dropped without a word.
    fn has_keys_for(&self, text: &str) -> bool {
        text.chars()
            .all(|c| c.is_ascii_graphic() || matches!(c, ' ' | '\n' | '\t'))
    }

    fn clipboard(&self) -> Option<&dyn Clipboard> {
        Some(self)
    }

    /// The portal does not tell where the pointer is.
    fn cursor(&self) -> Option<(i32, i32)> {
        None
    }

    /// Nor which program is in front.
    fn front(&self) -> Option<App> {
        None
    }
}
