//! The desktop's clipboard through the same portal session as the pointer and keys: on GNOME no other way is open to a
//! program without a window, and text a keyboard has no keys for (Chinese, emoji) can only be pasted. The person allows
//! it in the same window as the rest, once.

use std::io::Read;
use std::pin::{Pin, pin};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ashpd::desktop::Session;
use ashpd::desktop::clipboard::{Clipboard, SetSelectionOptions};
use ashpd::desktop::remote_desktop::RemoteDesktop;
use ashpd::zbus::{Connection, export::futures_core::Stream};
use tokio::io::AsyncWriteExt;

use super::failed;
use crate::backend::Result;

/// How text on a clipboard is called, the usual name first.
const TEXT: &[&str] = &["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];
/// The longest the program that owns the clipboard may take to hand its text over, and the most of it that is kept.
const HANDS_OVER: Duration = Duration::from_millis(800);
const MOST: u64 = 4 * 1024 * 1024;

/// The clipboard of a started session.
pub(super) struct Clip {
    portal: Clipboard,
    /// What this session last put on the clipboard; `None` once another program has put something there.
    ours: Arc<Mutex<Option<String>>>,
    /// How often it was handed over.
    taken: Arc<AtomicU64>,
}

async fn next<S: Stream>(stream: &mut Pin<&mut S>) -> Option<S::Item> {
    std::future::poll_fn(|cx| stream.as_mut().poll_next(cx)).await
}

/// Ask for the clipboard with a session that is not started yet; `None` where the desktop has no such thing.
pub(super) async fn ask(bus: &Connection, session: &Session<RemoteDesktop>) -> Option<Clipboard> {
    let portal = Clipboard::with_connection(bus.clone()).await.ok()?;
    let asked = portal.request(session, Default::default()).await;
    asked.is_ok().then_some(portal)
}

impl Clip {
    /// The clipboard the person allowed: from now on what is put there is given to whoever pastes.
    pub(super) fn of(portal: Clipboard, bus: &Connection) -> Self {
        let ours = Arc::<Mutex<Option<String>>>::default();
        let taken = Arc::<AtomicU64>::default();
        tokio::spawn(give(bus.clone(), ours.clone(), taken.clone()));
        tokio::spawn(watch(bus.clone(), ours.clone()));
        Self {
            portal,
            ours,
            taken,
        }
    }

    /// How often our text was handed over to a program that asked for it.
    pub(super) fn taken(&self) -> u64 {
        self.taken.load(Ordering::Acquire)
    }

    /// Put `text` on the clipboard.
    pub(super) async fn write(&self, session: &Session<RemoteDesktop>, text: String) -> Result<()> {
        let options = SetSelectionOptions::default().set_mime_types(TEXT);
        put(&self.ours, text, async {
            self.portal
                .set_selection(session, options)
                .await
                .map_err(failed)
        })
        .await
    }

    /// The text on the clipboard, if there is any.
    pub(super) async fn read(&self, session: &Session<RemoteDesktop>) -> Option<String> {
        if let Some(own) = lock(&self.ours).clone() {
            return Some(own);
        }
        let from = self.portal.selection_read(session, TEXT[0]).await.ok()?;
        let file = std::fs::File::from(std::os::fd::OwnedFd::from(from));
        let read = tokio::task::spawn_blocking(move || {
            let mut all = Vec::new();
            file.take(MOST).read_to_end(&mut all).ok()?;
            String::from_utf8(all).ok()
        });
        let text = tokio::time::timeout(HANDS_OVER, read).await.ok()?.ok()??;
        (!text.is_empty()).then_some(text)
    }
}

fn lock(m: &Mutex<Option<String>>) -> std::sync::MutexGuard<'_, Option<String>> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn put<F: std::future::Future<Output = Result<()>>>(
    ours: &Mutex<Option<String>>,
    text: String,
    set: F,
) -> Result<()> {
    *lock(ours) = Some(text);
    if let Err(e) = set.await {
        *lock(ours) = None;
        return Err(e);
    }
    Ok(())
}

/// Hand our text to every program that pastes it, until the session's connection is closed.
async fn give(bus: Connection, ours: Arc<Mutex<Option<String>>>, taken: Arc<AtomicU64>) {
    let Ok(portal) = Clipboard::with_connection(bus).await else {
        return;
    };
    let Ok(asked) = portal.receive_selection_transfer::<RemoteDesktop>().await else {
        return;
    };
    let mut asked = pin!(asked);
    while let Some((session, _, serial)) = next(&mut asked).await {
        let text = lock(&ours).clone().unwrap_or_default();
        let gave = async {
            let to = portal.selection_write(&session, serial).await.ok()?;
            let file = std::fs::File::from(std::os::fd::OwnedFd::from(to));
            let mut file = tokio::fs::File::from_std(file);
            file.write_all(text.as_bytes()).await.ok()?;
            file.flush().await.ok()
        };
        let done = tokio::time::timeout(HANDS_OVER, gave).await;
        let done = done.ok().flatten().is_some();
        if done {
            taken.fetch_add(1, Ordering::Release);
        }
        let _ = portal.selection_write_done(&session, serial, done).await;
    }
}

/// Notice that another program put something on the clipboard: what we put there is gone.
async fn watch(bus: Connection, ours: Arc<Mutex<Option<String>>>) {
    let Ok(portal) = Clipboard::with_connection(bus).await else {
        return;
    };
    let Ok(changed) = portal
        .receive_selection_owner_changed::<RemoteDesktop>()
        .await
    else {
        return;
    };
    let mut changed = pin!(changed);
    while let Some((_, now)) = next(&mut changed).await {
        if now.session_is_owner() != Some(true) {
            *lock(&ours) = None;
        }
    }
}

#[cfg(test)]
mod tests;
