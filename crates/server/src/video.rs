//! The live video of a screen on the server side (FR-scr-14): getting the encoder, grabbing this computer's
//! screen, and taking in the video a hand sends; the encoding and WebRTC themselves are in `anybot-stream`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anybot_machine::{Hub, parse_video, video_frame};
use anybot_screen::{Backend, Status};
use anybot_stream::{Au, Grab, Make, Out, Producer, Provision, Raster, Streams};
use anybot_tools::BoxFuture;
use tokio::sync::{Mutex, broadcast::error::RecvError, mpsc};

/// The file that makes the video come from a recorded picture instead of Cisco's encoder (only in a build
/// with the `fake-screen` feature, and in this crate's tests).
#[cfg(feature = "fake-screen")]
const FAKE_MARK: &str = "fake-screen";

/// Gets Cisco's encoder ready once, the first time somebody watches a screen.
pub struct Encoders {
    tools: PathBuf,
    fixed: bool,
    made: Mutex<Option<Arc<dyn Make>>>,
}

impl Encoders {
    /// The encoders of the program whose data folder is `data_dir`.
    pub fn new(data_dir: &Path) -> Self {
        #[cfg(feature = "fake-screen")]
        let marked = data_dir.join(FAKE_MARK).is_file();
        #[cfg(not(feature = "fake-screen"))]
        let marked = false;
        Self {
            tools: data_dir.join("tools"),
            fixed: cfg!(test) || marked,
            made: Mutex::new(None),
        }
    }

    /// The encoder, downloading Cisco's library first when it is not there; the error says why that did not work.
    pub async fn get(&self) -> Result<Arc<dyn Make>, anybot_stream::Error> {
        let mut made = self.made.lock().await;
        if let Some(m) = made.as_ref() {
            return Ok(m.clone());
        }
        let m: Arc<dyn Make> = match fixed().filter(|_| self.fixed) {
            Some(m) => m,
            None => {
                let lib = Provision::new(self.tools.clone()).ensure().await?;
                Arc::new(anybot_stream::CiscoMaker::new(lib))
            }
        };
        *made = Some(m.clone());
        Ok(m)
    }
}

/// The encoder of the recorded picture, in the builds that have it.
fn fixed() -> Option<Arc<dyn Make>> {
    #[cfg(any(test, feature = "fake-screen"))]
    {
        Some(Arc::new(anybot_stream::Fixed))
    }
    #[cfg(not(any(test, feature = "fake-screen")))]
    {
        None
    }
}

/// This computer's screen as pictures for the encoder.
pub struct BackendGrab(pub Arc<dyn Backend>);

impl Grab for BackendGrab {
    fn grab(&mut self) -> BoxFuture<'_, Option<Raster>> {
        Box::pin(async move {
            if !matches!(self.0.peek().await, Status::Ready) {
                return None;
            }
            let f = self.0.live().await.ok()?;
            Some(Raster {
                w: f.w,
                h: f.h,
                rgba: f.rgba,
            })
        })
    }
}

/// The video of this computer's screen.
pub struct LocalProducer {
    pub backend: Arc<dyn Backend>,
    pub make: Arc<dyn Make>,
}

impl Producer for LocalProducer {
    fn run(self: Arc<Self>, out: Out) -> BoxFuture<'static, ()> {
        Box::pin(anybot_stream::run(
            BackendGrab(self.backend.clone()),
            self.make.clone(),
            out,
        ))
    }
}

/// The video of a hand's screen, taken in from the hand's connection.
pub struct HandProducer {
    pub hub: Hub,
    pub id: i64,
}

impl Producer for HandProducer {
    fn run(self: Arc<Self>, out: Out) -> BoxFuture<'static, ()> {
        Box::pin(async move {
            let Ok(mut watch) = self.hub.watch(self.id).await else {
                return;
            };
            loop {
                // a frame, the end of the session, or (after a while) a turn to look at what the viewers want
                let got = tokio::select! {
                    g = watch.next_media() => Some(g),
                    () = tokio::time::sleep(std::time::Duration::from_millis(100)) => None,
                };
                match got {
                    Some(None) => return,
                    Some(Some(frame)) => {
                        if let Some((key, unit)) = parse_video(&frame) {
                            out.send(Au {
                                data: unit.to_vec(),
                                key,
                                at: std::time::Instant::now(),
                            });
                        }
                    }
                    None => {}
                }
                // a viewer needs a picture to start from: the hand starts its encoder again
                if out.take_key() {
                    match self.hub.watch(self.id).await {
                        Ok(w) => watch = w,
                        Err(_) => return,
                    }
                }
            }
        })
    }
}

/// What a hand sends its host of its screen: the encoded video, while the host asks for it.
pub struct HandVideo {
    pub backend: Arc<dyn Backend>,
    pub encoders: Arc<Encoders>,
}

impl HandVideo {
    /// Encode the screen into binary frames for `out`.
    pub async fn send(&self, out: mpsc::Sender<Vec<u8>>) {
        let Ok(make) = self.encoders.get().await else {
            return;
        };
        let video = Out::default();
        let mut rx = video.subscribe();
        let grab = anybot_stream::run(BackendGrab(self.backend.clone()), make, video.clone());
        let forward = async {
            loop {
                match rx.recv().await {
                    Ok(au) => {
                        if out.send(video_frame(au.key, &au.data)).await.is_err() {
                            return;
                        }
                    }
                    Err(RecvError::Lagged(_)) => video.want_key(),
                    Err(RecvError::Closed) => return,
                }
            }
        };
        tokio::select! {
            () = grab => {}
            () = forward => {}
        }
    }
}

/// The screens being watched on this server, and what makes their video.
#[derive(Clone)]
pub struct Video {
    pub streams: Streams,
    pub encoders: Arc<Encoders>,
}

impl std::fmt::Debug for Video {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Video")
    }
}

impl Video {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            streams: Streams::default(),
            encoders: Arc::new(Encoders::new(data_dir)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anybot_screen::test_support::FakeScreen;

    // FR-scr-14
    #[tokio::test]
    async fn the_hands_encoder_sends_binary_frames_that_start_with_a_key_picture() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/server-tests/video");
        let video = HandVideo {
            backend: Arc::new(FakeScreen::demo()),
            encoders: Arc::new(Encoders::new(&dir)),
        };
        let (tx, mut rx) = mpsc::channel(8);
        let task = tokio::spawn(async move { video.send(tx).await });
        let first = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv()).await;
        let frame = first.ok().flatten().unwrap_or_default();
        assert!(
            matches!(parse_video(&frame), Some((true, unit)) if unit.starts_with(&[0, 0, 0, 1]))
        );
        task.abort();
    }
}
