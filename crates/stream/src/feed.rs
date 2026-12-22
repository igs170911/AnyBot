//! The encoded video of one screen as it goes to the viewers: access units, what the viewers ask for (a picture
//! they can start from, a smaller video), and the loop that looks at, shrinks and encodes a screen.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anybot_tools::BoxFuture;
use tokio::sync::broadcast;

use crate::encoder::{Encoder, Make};
use crate::rate::{RATES, START};
use crate::yuv::{I420, Raster, convert, fit};

/// Once the screen has stayed the same this many looks in a row, it is looked at at half the rate.
const STILL_AFTER: u32 = 30;
/// How long one look waits for the screen to change, where the desktop tells: a newcomer waits that long at most.
const WAIT: Duration = Duration::from_millis(50);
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
    /// The step of the video each viewer's line can take.
    wants: Arc<std::sync::Mutex<HashMap<u64, usize>>>,
}

impl Default for Out {
    fn default() -> Self {
        Self {
            tx: broadcast::channel(16).0,
            key: Arc::new(AtomicBool::new(true)),
            error: Arc::default(),
            wants: Arc::default(),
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

    /// The viewer `who` can take the step `step` of [`RATES`] (`None`: it left).
    pub fn wants(&self, who: u64, step: Option<usize>) {
        let mut wants = self
            .wants
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match step {
            Some(s) => wants.insert(who, s.min(RATES.len() - 1)),
            None => wants.remove(&who),
        };
    }

    /// The step to encode at: what the slowest line takes, as everyone gets the same video.
    pub fn step(&self) -> usize {
        let wants = self
            .wants
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        wants.values().copied().max().unwrap_or(START)
    }

    /// A new listener.
    pub fn subscribe(&self) -> broadcast::Receiver<Arc<Au>> {
        self.tx.subscribe()
    }
}

/// What a look at a screen gave.
pub enum Look {
    Now(Raster),
    /// It has not changed since the last look.
    Same,
    /// It cannot be looked at now.
    Blind,
}

/// Looks at a screen.
pub trait Grab: Send {
    /// The screen: with no `wait` as it is now, else as soon as it differs from the last look, or [`Look::Same`] when
    /// it did not within `wait`. A desktop that cannot tell what changed always gives the screen of now.
    fn look(&mut self, wait: Duration) -> BoxFuture<'_, Look>;
}

/// The encoder at work, and what it last encoded.
struct Work {
    enc: Box<dyn Encoder>,
    pic: I420,
    step: usize,
    last: Option<Raster>,
}

impl Work {
    fn new(make: &dyn Make, step: usize, size: (usize, usize)) -> Result<Self, String> {
        let enc = make.make(&RATES[step]).map_err(|e| e.to_string())?;
        Ok(Self {
            enc,
            pic: I420::new(size.0, size.1),
            step,
            last: None,
        })
    }

    /// Encode `now`; `None` when it is what was encoded last and `anyway` is not asked.
    fn encode(&mut self, now: Raster, key: bool, anyway: bool) -> Option<Result<Vec<u8>, String>> {
        let same = self.last.as_ref() == Some(&now);
        if same && !anyway {
            return None;
        }
        if !same {
            convert(&now, &mut self.pic, threads());
            self.last = Some(now);
        }
        Some(self.enc.encode(&self.pic, key).map_err(|e| e.to_string()))
    }
}

/// Half of this computer, and no more than helps.
fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 4))
}

fn is_key(data: &[u8]) -> bool {
    // an IDR slice (NAL type 5) anywhere in the unit
    data.windows(4)
        .any(|w| w[..3] == [0, 0, 1] && w[3] & 0x1f == 5)
}

/// Encode `raster` and send it. Gives the encoder back, and whether the picture was sent, the same as the last, or
/// owed (left out by the encoder, or failed).
async fn send(
    mut work: Work,
    raster: Raster,
    (key, anyway): (bool, bool),
    out: &Out,
) -> Option<(Work, Done)> {
    let at = Instant::now();
    let (work, data) = tokio::task::spawn_blocking(move || {
        let data = work.encode(raster, key, anyway);
        (work, data)
    })
    .await
    .ok()?;
    let done = match data {
        None => Done::Same,
        Some(Ok(data)) if !data.is_empty() => {
            out.set_error(None);
            out.send(Au {
                key: is_key(&data),
                data,
                at,
            });
            Done::Sent
        }
        Some(Ok(_)) => Done::Owed,
        Some(Err(why)) => {
            out.set_error(Some(why));
            Done::Owed
        }
    };
    if key && done == Done::Owed {
        out.want_key();
    }
    Some((work, done))
}

#[derive(PartialEq)]
enum Done {
    Sent,
    Same,
    Owed,
}

/// Look at `screen` up to sixty times a second, and send what changed (and, when asked or once a second, the same
/// again) encoded to `out`, until the task is dropped. A screen that cannot be looked at is tried again, and nothing
/// is sent meanwhile: a viewer that hears nothing for a while knows the picture is not of now (INV-live-1).
pub async fn run(mut screen: impl Grab, make: Arc<dyn Make>, out: Out) {
    let mut work: Option<Work> = None;
    let mut sent = Instant::now();
    let mut next = Instant::now();
    let mut still = 0u32;
    // the encoder left the last change out to keep the bit rate: it is not to be waited for until something else changes
    let mut owed = false;
    loop {
        let step = out.step();
        let key = out.take_key();
        let anyway = key || owed || sent.elapsed() >= KEEPALIVE;
        let now = anyway || work.as_ref().is_none_or(|w| w.step != step);
        let look = screen.look(if now { Duration::ZERO } else { WAIT }).await;
        let looked = Instant::now();
        let mut period = Duration::from_secs(1) / RATES[step].fps;
        match look {
            Look::Now(r) => {
                let size = fit(r.w as usize, r.h as usize, RATES[step].width);
                let fits = |w: &Work| (w.pic.w, w.pic.h) == size && w.step == step;
                let ready = match work.take().filter(fits) {
                    Some(w) => Ok((w, key)),
                    None => Work::new(make.as_ref(), step, size).map(|w| (w, true)),
                };
                match ready {
                    Ok((w, key)) => {
                        let Some((w, done)) = send(w, r, (key, anyway), &out).await else {
                            // its thread panicked: whoever looks after this loop starts it again
                            out.set_error(Some("the encoder stopped".to_owned()));
                            return;
                        };
                        work = Some(w);
                        owed = done == Done::Owed;
                        if done == Done::Sent {
                            sent = looked;
                        }
                        still = if done == Done::Same { still + 1 } else { 0 };
                    }
                    Err(why) => {
                        out.set_error(Some(why));
                        out.want_key();
                    }
                }
            }
            Look::Same if !key => continue,
            Look::Same | Look::Blind => {
                still = STILL_AFTER;
                if key {
                    out.want_key();
                }
            }
        }
        if still >= STILL_AFTER {
            period *= 2;
        }
        next = (next + period).max(looked);
        tokio::time::sleep_until(next.into()).await;
    }
}

#[cfg(test)]
mod tests;
