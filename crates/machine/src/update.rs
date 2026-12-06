//! Hands following the host's version (FR-set-27): the person asks, the host
//! remembers which machines should update and drops their connection; when
//! such a hand says hello again it gets [`Msg::Update`] instead of
//! [`Msg::Ready`] (so a hand whose protocol no longer matches can update too),
//! with the program in binary frames. The hand checks everything itself
//! ([`SelfUpdate`]), puts the program in place and starts again.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anybot_tools::BoxFuture;
use tokio::io::AsyncReadExt;
use tokio::sync::mpsc;

use crate::hand::Over;
use crate::hub::lock;
use crate::{BLOB_BYTES, Caps, Hub, Link, Msg, update_frame};

/// How long the host waits for the hand to say how its update went.
const REPLY_WAIT: Duration = Duration::from_secs(120);

/// The program of the host's version for one system, ready to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateFile {
    /// The signed release list, as published.
    pub list: String,
    /// Its signature.
    pub sig: String,
    /// The program, already checked by the host.
    pub path: PathBuf,
    /// Its size in bytes.
    pub size: u64,
}

/// Where the host gets the program for a hand (the server: from the release
/// list kept for its own version, downloading that system's file once).
pub trait UpdateSource: Send + Sync {
    /// The program for `os` and `arch`, or why there is none.
    fn program_for<'a>(
        &'a self,
        os: &'a str,
        arch: &'a str,
    ) -> BoxFuture<'a, Result<UpdateFile, String>>;
}

/// How a hand takes an update: check the list with its own key, take the
/// program from `pieces` (the binary frames as they come), check it, try it,
/// put it in place. The version it is now, or why not.
pub trait SelfUpdate: Send + Sync {
    /// Do it.
    fn apply<'a>(
        &'a self,
        list: String,
        sig: String,
        size: u64,
        pieces: &'a mut mpsc::Receiver<Vec<u8>>,
    ) -> BoxFuture<'a, Result<String, String>>;
}

impl Hub {
    /// Let hands that should update get their program from `source`.
    pub fn set_update_source(&self, source: Arc<dyn UpdateSource>) {
        *lock(&self.inner.update_source) = Some(source);
    }

    /// Have the machines `ids` update at their next hello; the connected ones
    /// are dropped so that they say hello again at once.
    pub fn want_update(&self, ids: &[i64]) {
        lock(&self.inner.wanted).extend(ids.iter().copied());
        let live = lock(&self.inner.live);
        for id in ids {
            if let Some(l) = live.get(id) {
                l.again.notify_one();
            }
        }
    }

    /// Whether machine `id` is waiting to update.
    pub fn update_wanted(&self, id: i64) -> bool {
        lock(&self.inner.wanted).contains(&id)
    }

    /// At a hello: send the update when machine `id` should update and can.
    /// True when it was sent (the connection then ends).
    pub(crate) async fn offer_update(&self, link: &mut Link, id: i64, caps: &Caps) -> bool {
        if !caps.updates || !self.update_wanted(id) {
            return false;
        }
        let Some(source) = lock(&self.inner.update_source).clone() else {
            return false;
        };
        // one try per ask: a hand that fails comes back as it was
        lock(&self.inner.wanted).remove(&id);
        let file = match source.program_for(&caps.os, &caps.arch).await {
            Ok(f) => f,
            Err(why) => {
                eprintln!("no update for machine {id}: {why}");
                return false;
            }
        };
        let sent = send_program(link, &file).await;
        if sent {
            wait_reply(link, id).await;
        }
        let _ = self.inner.changes.send(id);
        true
    }
}

/// The update message, then the program in pieces.
async fn send_program(link: &Link, file: &UpdateFile) -> bool {
    let msg = Msg::Update {
        list: file.list.clone(),
        sig: file.sig.clone(),
        size: file.size,
    };
    if !link.send(&msg).await {
        return false;
    }
    let Ok(mut f) = tokio::fs::File::open(&file.path).await else {
        return false;
    };
    let mut buf = vec![0u8; BLOB_BYTES];
    loop {
        let n = match f.read(&mut buf).await {
            Ok(0) => return true,
            Ok(n) => n,
            Err(_) => return false,
        };
        if link.media_tx.send(update_frame(&buf[..n])).await.is_err() {
            return false;
        }
    }
}

async fn wait_reply(link: &mut Link, id: i64) {
    let reply = tokio::time::timeout(REPLY_WAIT, link.rx.recv()).await;
    match reply.ok().flatten().as_deref().and_then(Msg::parse) {
        Some(Msg::Updated { version }) => eprintln!("machine {id} updated to {version}"),
        Some(Msg::UpdateFailed { why }) => eprintln!("machine {id} did not update: {why}"),
        _ => eprintln!("machine {id} did not say how its update went"),
    }
}

impl crate::Hand {
    /// Take the update the host sent and tell it how that went.
    pub(crate) async fn take_update(
        &self,
        link: &mut Link,
        list: String,
        sig: String,
        size: u64,
    ) -> Over {
        let Some(u) = self.self_update.clone() else {
            return Over::Dropped;
        };
        match u.apply(list, sig, size, &mut link.media_rx).await {
            Ok(version) => {
                link.send(&Msg::Updated {
                    version: version.clone(),
                })
                .await;
                Over::Updated(version)
            }
            Err(why) => {
                eprintln!("the update was not taken: {why}");
                link.send(&Msg::UpdateFailed { why }).await;
                Over::Dropped
            }
        }
    }
}
