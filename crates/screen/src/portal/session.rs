//! The RemoteDesktop portal session on its own thread and runtime: started
//! once (the desktop's permission window, or its remembered answer), then
//! every batch of steps is sent in order until the `Portal` is dropped.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::mpsc::SyncSender;
use std::time::Duration;

use ashpd::desktop::remote_desktop::{
    Axis, DeviceType, KeyState, RemoteDesktop, SelectDevicesOptions, StartOptions,
};
use ashpd::desktop::screencast::{Screencast, SelectSourcesOptions, SourceType};
use ashpd::desktop::{PersistMode, ResponseError, Session};
use ashpd::zbus::{Connection, connection::Builder};
use ashpd::{PortalError, zbus::Error as BusError};
use serde_json::json;
use tokio::sync::mpsc::UnboundedReceiver;

use super::clip::{self, Clip};
use super::front::{self, Mended};
use super::{Job, Op, Started, failed, gone, sharing};
use crate::backend::{Error, NotReady, Result as Did};
use crate::locate;

/// The session and the stream the pointer is placed on.
struct Open {
    bus: Connection,
    remote: RemoteDesktop,
    session: Session<RemoteDesktop>,
    node: u32,
    /// Where the stream's monitor is on the desktop.
    corner: (i32, i32),
    /// The clipboard, when the person allowed it.
    clip: Option<Clip>,
}

/// The left shift key.
const SHIFT_KEY: i32 = 0xffe1;

static MENDED: LazyLock<Mended> = LazyLock::new(Mended::default);

/// Why the portal cannot be used, from one of its errors.
fn reason(e: &ashpd::Error) -> NotReady {
    match e {
        ashpd::Error::Response(ResponseError::Cancelled) => NotReady::new("portal_declined"),
        ashpd::Error::PortalNotFound(_) => NotReady::new("portal_missing"),
        other => NotReady::with("portal_failed", json!({"why": other.to_string()})),
    }
}

/// The user's session bus; a program not started from the desktop finds it in the runtime folder.
async fn connect() -> Result<Connection, NotReady> {
    if let Ok(c) = Connection::session().await {
        return Ok(c);
    }
    let dir = locate::runtime_dir().ok_or_else(|| NotReady::new("portal_missing"))?;
    let address = format!("unix:path={}", dir.join("bus").display());
    let failed =
        |e: ashpd::zbus::Error| NotReady::with("portal_failed", json!({"why": e.to_string()}));
    Builder::address(address.as_str())
        .map_err(failed)?
        .build()
        .await
        .map_err(failed)
}

fn read_token(path: Option<&Path>) -> Option<String> {
    let t = std::fs::read_to_string(path?).ok()?;
    let t = t.trim();
    (!t.is_empty()).then(|| t.to_owned())
}

/// Keep the desktop's token for the answer, so the user is not asked again. An answer that does not let us press
/// anything (the screen was shared, its switch for control left off) is not kept, or the next try would get it again.
pub(super) fn keep_answer(path: &Path, token: Option<&str>) {
    let _ = match token {
        Some(t) => std::fs::write(path, t),
        None => std::fs::remove_file(path),
    };
}

/// Ask for the keyboard and the pointer on one monitor; the stream gives the pointer its coordinates.
async fn open(token: Option<&Path>) -> Result<(Open, Started), NotReady> {
    let conn = connect().await?;
    let missing = |_: ashpd::Error| NotReady::new("portal_missing");
    let remote = RemoteDesktop::with_connection(conn.clone())
        .await
        .map_err(missing)?;
    let cast = Screencast::with_connection(conn.clone())
        .await
        .map_err(missing)?;
    let wanted = DeviceType::Keyboard | DeviceType::Pointer;
    let have = remote.available_device_types().await.map_err(missing)?;
    if !have.contains(wanted) {
        return Err(NotReady::new("portal_missing"));
    }
    let session = remote
        .create_session(Default::default())
        .await
        .map_err(|e| reason(&e))?;
    let saved = read_token(token);
    let devices = SelectDevicesOptions::default()
        .set_devices(wanted)
        .set_persist_mode(PersistMode::ExplicitlyRevoked)
        .set_restore_token(saved.as_deref());
    let sources = SelectSourcesOptions::default()
        .set_sources(ashpd::enumflags2::BitFlags::from(SourceType::Monitor))
        .set_multiple(false);
    let mut clipboard = None;
    let started = async {
        remote.select_devices(&session, devices).await?.response()?;
        cast.select_sources(&session, sources).await?.response()?;
        clipboard = clip::ask(&conn, &session).await;
        remote
            .start(&session, None, StartOptions::default())
            .await?
            .response()
    }
    .await
    .map_err(|e| reason(&e))?;
    let given = started.devices().contains(wanted);
    if let Some(path) = token {
        keep_answer(path, started.restore_token().filter(|_| given));
    }
    if !given {
        return Err(NotReady::new("portal_declined"));
    }
    let stream = started
        .streams()
        .first()
        .ok_or_else(|| NotReady::with("portal_failed", json!({"why": "no screen was shared"})))?;
    let node = stream.pipe_wire_node_id();
    let allowed = started.is_clipboard_enabled();
    let ready = Started {
        size: stream.size(),
        node,
        partly: clipboard.is_some() && !allowed,
    };
    let clip = clipboard.filter(|_| allowed).map(|c| Clip::of(c, &conn));
    Ok((
        Open {
            clip,
            bus: conn,
            remote,
            session,
            node,
            corner: stream.position().unwrap_or_default(),
        },
        ready,
    ))
}

/// Open a session, once more when the desktop's portal had to be started again for it.
async fn open_mended(token: Option<&Path>) -> Result<(Open, Started), NotReady> {
    let mut opened = open(token).await;
    if let Err(why) = &opened
        && matches!(why.code.as_str(), "portal_missing" | "portal_failed")
        && let Ok(bus) = connect().await
        && front::mend(&bus, &MENDED).await
    {
        opened = open(token).await;
    }
    if opened.is_ok() {
        MENDED.worked();
    }
    opened
}

fn state(down: bool) -> KeyState {
    if down {
        KeyState::Pressed
    } else {
        KeyState::Released
    }
}

/// Whether the session (or the bus it is on) is no more, so that nothing sent to it can work again.
fn ended(e: &ashpd::Error) -> bool {
    match e {
        ashpd::Error::Zbus(BusError::InputOutput(_))
        | ashpd::Error::Portal(PortalError::ZBus(BusError::InputOutput(_))) => true,
        other => other.to_string().contains("Invalid session"),
    }
}

/// A point of the stream on the desktop.
fn on_desktop(corner: (i32, i32), (x, y): (f64, f64)) -> (i32, i32) {
    (corner.0 + x.floor() as i32, corner.1 + y.floor() as i32)
}

/// Send the steps of one batch in order, each answered before the next; none when the session is over or the batch
/// presses what ends it. A batch of no steps only asks whether the session is over.
async fn play(o: &Open, ops: &[Op]) -> Did<()> {
    if front::forgot(&o.bus).await {
        return Err(gone("the program behind the desktop's portal ended"));
    }
    if let Some(at) = sharing::pressed_at(ops)
        && sharing::is_stop(&o.bus, on_desktop(o.corner, at)).await
    {
        return Err(Error::NotReady(NotReady::new("stops_sharing")));
    }
    let (r, s) = (&o.remote, &o.session);
    for op in ops {
        let sent = match *op {
            Op::Move(x, y) => {
                r.notify_pointer_motion_absolute(s, o.node, x, y, Default::default())
                    .await
            }
            Op::Button(b, down) => {
                r.notify_pointer_button(s, b, state(down), Default::default())
                    .await
            }
            Op::Scroll(n) => {
                r.notify_pointer_axis_discrete(s, Axis::Vertical, n, Default::default())
                    .await
            }
            Op::ScrollHorizontal(n) => {
                r.notify_pointer_axis_discrete(s, Axis::Horizontal, n, Default::default())
                    .await
            }
            Op::Pan(dx, dy) => r.notify_pointer_axis(s, dx, dy, Default::default()).await,
            Op::Key(k, down) => {
                r.notify_keyboard_keysym(s, k, state(down), Default::default())
                    .await
            }
            Op::Wait(ms) => {
                tokio::time::sleep(Duration::from_millis(ms)).await;
                Ok(())
            }
        };
        sent.map_err(|e| if ended(&e) { gone(&e) } else { failed(&e) })?;
    }
    Ok(())
}

/// Do one job and answer it; whether the session is over.
async fn work(open: &Open, job: Job) -> bool {
    match job {
        Job::Play(ops, reply) => {
            let did = play(open, &ops).await;
            let over = matches!(did, Err(Error::Gone(_)));
            let _ = reply.send(did);
            return over;
        }
        Job::Copy(text, reply) => {
            let did = match &open.clip {
                Some(c) => c.write(&open.session, text).await,
                None => Err(Error::NotReady(NotReady::new("no_clipboard"))),
            };
            let _ = reply.send(did);
        }
        Job::Copied(reply) => {
            let text = match &open.clip {
                Some(c) => c.read(&open.session).await,
                None => None,
            };
            let _ = reply.send(Ok(text));
        }
        Job::Taken(reply) => {
            let _ = reply.send(Ok(open.clip.as_ref().map(Clip::taken)));
        }
    }
    false
}

/// Have the desktop make the keyboard and the pointer now. It makes each with the first thing sent to it, and where the
/// computer has no other the programs do not hear that first key or click: here it is one that does nothing.
async fn wake(o: &Open) {
    let keys = [Op::Key(SHIFT_KEY, true), Op::Key(SHIFT_KEY, false)];
    let _ = play(o, &keys).await;
    let still = o
        .remote
        .notify_pointer_motion(&o.session, 0.0, 0.0, Default::default());
    let _ = still.await;
}

async fn serve(
    token: Option<PathBuf>,
    ready: &SyncSender<Result<Started, NotReady>>,
    mut jobs: UnboundedReceiver<Job>,
) {
    let (open, started) = match open_mended(token.as_deref()).await {
        Ok(o) => o,
        Err(why) => {
            let _ = ready.send(Err(why));
            return;
        }
    };
    // the caller gave up waiting for the answer: the session is closed again (the token is kept)
    if ready.send(Ok(started)).is_ok() {
        wake(&open).await;
        while let Some(job) = jobs.recv().await {
            if work(&open, job).await {
                return;
            }
        }
    }
    let _ = open.session.close().await;
}

/// The thread's body: its own runtime, the session, then the batches until the sender is dropped.
pub(super) fn run(
    token: Option<PathBuf>,
    ready: &SyncSender<Result<Started, NotReady>>,
    jobs: UnboundedReceiver<Job>,
) {
    match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt.block_on(serve(token, ready, jobs)),
        Err(e) => {
            let _ = ready.send(Err(NotReady::with(
                "portal_failed",
                json!({"why": e.to_string()}),
            )));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saying_no_is_declined_and_other_errors_carry_their_reason() {
        let no = reason(&ashpd::Error::Response(ResponseError::Cancelled));
        assert_eq!(no.code, "portal_declined");
        let other = reason(&ashpd::Error::Response(ResponseError::Other));
        assert_eq!(other.code, "portal_failed");
        assert!(other.params["why"].is_string());
    }

    // INV-live-4: what the portal answers after the desktop's side of it was ended (out of memory, a new login)
    #[test]
    fn a_session_the_portal_no_longer_knows_is_over_and_another_refusal_is_not() {
        let said = |why: &str| {
            ended(&ashpd::Error::Portal(PortalError::ZBus(BusError::Failure(
                why.to_owned(),
            ))))
        };
        assert!(said(
            "org.freedesktop.DBus.Error.AccessDenied: Invalid session"
        ));
        assert!(!said(
            "org.freedesktop.DBus.Error.AccessDenied: Session is not allowed to call Notify methods"
        ));
        let closed = std::io::Error::from(std::io::ErrorKind::BrokenPipe);
        assert!(ended(&ashpd::Error::Zbus(BusError::InputOutput(
            closed.into()
        ))));
        assert!(!ended(&ashpd::Error::NoResponse));
    }

    #[test]
    fn a_point_of_a_second_monitor_is_told_where_it_is_on_the_desktop() {
        assert_eq!(on_desktop((0, 0), (1080.9, 16.0)), (1080, 16));
        assert_eq!(on_desktop((1920, -40), (0.0, 50.2)), (1920, 10));
    }

    #[test]
    fn an_answer_that_lets_us_press_nothing_is_not_kept() {
        let dir = anybot_store::scratch::path("screen-tests", "portal-answer");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("token");
        keep_answer(&file, Some("yes"));
        assert_eq!(read_token(Some(&file)).as_deref(), Some("yes"));
        keep_answer(&file, None);
        assert_eq!(read_token(Some(&file)), None);
    }

    #[test]
    fn the_saved_token_is_read_trimmed_and_an_empty_one_is_none() {
        let dir = anybot_store::scratch::path("screen-tests", "portal-token");
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("token");
        std::fs::write(&file, "abc\n").unwrap();
        assert_eq!(read_token(Some(&file)).as_deref(), Some("abc"));
        std::fs::write(&file, " \n").unwrap();
        assert_eq!(read_token(Some(&file)), None);
        assert_eq!(read_token(None), None);
        assert_eq!(read_token(Some(&dir.join("absent"))), None);
    }
}
