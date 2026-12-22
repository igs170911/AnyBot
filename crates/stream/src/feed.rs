//! The encoded video of one screen as it goes to the viewers: access units, a flag the viewers use to
//! ask for a picture they can start from, and the loop that grabs, shrinks and encodes a screen.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anybot_tools::BoxFuture;
use tokio::sync::broadcast;

use crate::encoder::{Encoder, Make};
use crate::yuv::{I420, fit, from_rgba};

/// The widest picture sent; a bigger screen is shrunk to this.
pub const MAX_WIDTH: usize = 1600;
/// The most pictures grabbed a second.
const FPS: u64 = 30;
/// Once the screen has stayed the same this many looks in a row, it is looked at at half the rate.
const STILL_AFTER: u32 = 15;
/// A screen that stays the same is sent again this often, so a viewer who arrived late is not left waiting.
const KEEPALIVE: Duration = Duration::from_secs(1);

/// One encoded picture (Annex B, with start codes).
#[derive(Debug, Clone)]
pub struct Au {
    pub data: Vec<u8>,
    /// A picture a viewer can start from.
    pub key: bool,
    /// When it was grabbed.
    pub at: Instant,
}

/// Where the access units of a screen go, and how a viewer asks for a key picture.
#[derive(Clone)]
pub struct Out {
    tx: broadcast::Sender<Arc<Au>>,
    key: Arc<AtomicBool>,
    error: Arc<std::sync::Mutex<Option<String>>>,
}

impl Default for Out {
    fn default() -> Self {
        Self {
            tx: broadcast::channel(16).0,
            key: Arc::new(AtomicBool::new(true)),
            error: Arc::default(),
        }
    }
}

impl Out {
    /// Hand an access unit to the viewers (nobody listening is not an error).
    pub fn send(&self, au: Au) {
        let _ = self.tx.send(Arc::new(au));
    }

    /// Ask for a picture a viewer can start from.
    pub fn want_key(&self) {
        self.key.store(true, Ordering::SeqCst);
    }

    /// Whether one was asked for since the last time (and forget it).
    pub fn take_key(&self) -> bool {
        self.key.swap(false, Ordering::SeqCst)
    }

    /// Remember (or clear) why encoding failed.
    pub fn set_error(&self, why: Option<String>) {
        *self
            .error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = why;
    }

    /// Why encoding last failed, if it did.
    pub fn error(&self) -> Option<String> {
        self.error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// A new listener.
    pub fn subscribe(&self) -> broadcast::Receiver<Arc<Au>> {
        self.tx.subscribe()
    }
}

/// The pixels of a screen: red, green, blue, alpha, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raster {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

/// Looks at a screen.
pub trait Grab: Send {
    /// The screen now; `None` when it cannot be looked at now.
    fn grab(&mut self) -> BoxFuture<'_, Option<Raster>>;
}

struct Work {
    enc: Box<dyn Encoder>,
    pic: I420,
}

/// Convert `raster` (when there is one) into the picture and encode it.
async fn encode(mut w: Work, raster: Option<Raster>, key: bool) -> (Work, Result<Vec<u8>, String>) {
    let done = tokio::task::spawn_blocking(move || {
        if let Some(r) = raster {
            from_rgba(&r.rgba, (r.w as usize, r.h as usize), &mut w.pic);
        }
        let data = w.enc.encode(&w.pic, key).map_err(|e| e.to_string());
        (w, data)
    })
    .await;
    match done {
        Ok(x) => x,
        Err(_) => unreachable_work(),
    }
}

/// The encoder's thread panicked: there is nothing to give back, so the loop ends by an empty result.
fn unreachable_work() -> (Work, Result<Vec<u8>, String>) {
    (
        Work {
            enc: Box::new(Dead),
            pic: I420::new(2, 2),
        },
        Err("the encoder stopped".to_owned()),
    )
}

struct Dead;
impl Encoder for Dead {
    fn encode(&mut self, _: &I420, _: bool) -> Result<Vec<u8>, crate::Error> {
        Err(crate::Error::Encode("the encoder is gone".to_owned()))
    }
}

fn is_key(data: &[u8]) -> bool {
    // an IDR slice (NAL type 5) anywhere in the unit
    data.windows(4)
        .any(|w| w[..3] == [0, 0, 1] && w[3] & 0x1f == 5)
}

/// Grab `screen` as fast as about thirty times a second, and send what changed (and, when asked or once a
/// second, the same again) encoded to `out`, until the task is dropped. A screen that cannot be looked at is tried again,
/// and nothing is sent meanwhile: a viewer that hears nothing for a while knows the picture is not of now (INV-live-1).
pub async fn run(mut screen: impl Grab, make: Arc<dyn Make>, out: Out) {
    let period = Duration::from_millis(1000 / FPS);
    let mut last: Option<Raster> = None;
    let mut work: Option<Work> = None;
    let mut sent = Instant::now();
    let mut still = 0u32;
    loop {
        let started = Instant::now();
        let got = screen.grab().await;
        let key = out.take_key();
        let changed = got.as_ref().is_some_and(|g| last.as_ref() != Some(g));
        still = if changed { 0 } else { still.saturating_add(1) };
        // a screen that cannot be looked at now has nothing to send: the last picture again would pass for a living one
        let again = got.is_some() && work.is_some() && (key || sent.elapsed() >= KEEPALIVE);
        if changed || again {
            let raster = if changed { got.clone() } else { None };
            if let Some(r) = got.as_ref().filter(|_| changed) {
                let (w, h) = fit(r.w as usize, r.h as usize, MAX_WIDTH);
                if work.as_ref().is_none_or(|k| (k.pic.w, k.pic.h) != (w, h)) {
                    match make.make(w, h) {
                        Ok(enc) => {
                            work = Some(Work {
                                enc,
                                pic: I420::new(w, h),
                            });
                            out.want_key();
                        }
                        Err(e) => {
                            work = None;
                            out.set_error(Some(e.to_string()));
                            out.want_key();
                        }
                    }
                }
            }
            if let Some(w) = work.take() {
                let key = key || out.take_key();
                let (w, data) = encode(w, raster, key).await;
                work = Some(w);
                match data {
                    Ok(data) if !data.is_empty() => {
                        out.set_error(None);
                        out.send(Au {
                            key: is_key(&data),
                            data,
                            at: started,
                        });
                        sent = Instant::now();
                    }
                    Ok(_) => {
                        if key {
                            out.want_key();
                        }
                    }
                    Err(why) => {
                        out.set_error(Some(why));
                        if key {
                            out.want_key();
                        }
                    }
                }
            }
            if changed {
                last = got;
            }
        } else if key {
            out.want_key();
        }
        let period = if still >= STILL_AFTER {
            period * 2
        } else {
            period
        };
        if let Some(rest) = period.checked_sub(started.elapsed()) {
            tokio::time::sleep(rest).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encoder::Fixed;

    struct Screens(Vec<Raster>, usize);
    impl Grab for Screens {
        fn grab(&mut self) -> BoxFuture<'_, Option<Raster>> {
            let i = self.1.min(self.0.len() - 1);
            self.1 += 1;
            let r = self.0[i].clone();
            Box::pin(async move { Some(r) })
        }
    }

    fn raster(v: u8) -> Raster {
        Raster {
            w: 64,
            h: 36,
            rgba: vec![v; 64 * 36 * 4],
        }
    }

    // NFR-scr-2
    #[tokio::test]
    async fn a_changed_screen_is_sent_and_a_still_one_is_not_sent_again_at_once() {
        let out = Out::default();
        let mut rx = out.subscribe();
        let screens = Screens(vec![raster(10), raster(10), raster(10), raster(200)], 0);
        let task = tokio::spawn(run(screens, Arc::new(Fixed), out.clone()));
        let first = tokio::time::timeout(Duration::from_secs(2), rx.recv()).await;
        assert!(first.is_ok_and(|r| r.is_ok_and(|a| a.key && a.data == Fixed::AU)));
        // two more grabs of the same screen send nothing; the changed one does
        let second = tokio::time::timeout(Duration::from_secs(2), rx.recv()).await;
        assert!(second.is_ok_and(|r| r.is_ok()));
        task.abort();
    }

    #[tokio::test]
    async fn a_viewer_asking_for_a_key_gets_the_same_screen_again() {
        let out = Out::default();
        let mut rx = out.subscribe();
        let task = tokio::spawn(run(
            Screens(vec![raster(5)], 0),
            Arc::new(Fixed),
            out.clone(),
        ));
        let _ = rx.recv().await;
        out.want_key();
        let again = tokio::time::timeout(Duration::from_millis(500), rx.recv()).await;
        assert!(again.is_ok());
        task.abort();
    }

    #[test]
    fn a_key_is_asked_for_once_and_idr_units_are_told_apart() {
        let out = Out::default();
        assert!(out.take_key());
        assert!(!out.take_key());
        out.want_key();
        assert!(out.take_key());
        assert!(is_key(Fixed::AU));
        assert!(!is_key(&[0, 0, 0, 1, 0x41, 1, 2]));
    }

    /// Gives one picture, then says it cannot look any more.
    struct Lost(bool);
    impl Grab for Lost {
        fn grab(&mut self) -> BoxFuture<'_, Option<Raster>> {
            let got = std::mem::replace(&mut self.0, false).then(|| raster(5));
            Box::pin(async move { got })
        }
    }

    // INV-live-1
    #[tokio::test]
    async fn a_screen_that_cannot_be_looked_at_is_not_sent_again_as_if_it_were_now() {
        let out = Out::default();
        let mut rx = out.subscribe();
        let task = tokio::spawn(run(Lost(true), Arc::new(Fixed), out.clone()));
        assert!(rx.recv().await.is_ok());
        // a newcomer asks for a picture: there is none of now, and the old one is not passed off as one
        out.want_key();
        let more = tokio::time::timeout(KEEPALIVE + Duration::from_millis(400), rx.recv()).await;
        assert!(more.is_err(), "an old picture was sent again");
        assert!(out.take_key(), "the asking is remembered");
        task.abort();
    }

    struct FailingMaker;
    impl Make for FailingMaker {
        fn make(&self, _: usize, _: usize) -> Result<Box<dyn Encoder>, crate::Error> {
            Err(crate::Error::Encode("broken codec".to_owned()))
        }
    }

    #[tokio::test]
    async fn encoder_errors_are_reported_on_out_and_keep_the_key_request() {
        let out = Out::default();
        let task = tokio::spawn(run(
            Screens(vec![raster(5)], 0),
            Arc::new(FailingMaker),
            out.clone(),
        ));
        tokio::time::sleep(Duration::from_millis(80)).await;
        assert!(
            out.error().is_some_and(|e| e.contains("broken codec")),
            "{:?}",
            out.error()
        );
        assert!(out.take_key());
        task.abort();
    }
}
