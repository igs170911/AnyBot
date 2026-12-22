//! The live video of a screen on the server side (FR-scr-14): getting the encoder, grabbing this computer's
//! screen, and taking in the video a hand sends; the encoding and WebRTC themselves are in `anybot-stream`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use anybot_machine::{Hub, parse_video, parse_video_error, video_error_frame, video_frame};
use anybot_screen::{Backend, Error, Status};
use anybot_stream::{Au, Grab, Line, Look, Make, Out, Producer, Provision, Raster, Streams};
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
    /// Tests: say this instead of getting an encoder.
    #[cfg(test)]
    broken: Option<String>,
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
            #[cfg(test)]
            broken: None,
            made: Mutex::new(None),
        }
    }

    /// Encoders that cannot be had, for the tests.
    #[cfg(test)]
    pub fn broken(why: &str) -> Self {
        Self {
            broken: Some(why.to_owned()),
            ..Self::new(Path::new("."))
        }
    }

    /// The encoder, downloading Cisco's library first when it is not there; the error says why that did not work.
    pub async fn get(&self) -> Result<Arc<dyn Make>, anybot_stream::Error> {
        #[cfg(test)]
        if let Some(why) = &self.broken {
            return Err(anybot_stream::Error::NotReady { why: why.clone() });
        }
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
    fn look(&mut self, wait: std::time::Duration) -> BoxFuture<'_, Look> {
        Box::pin(async move {
            // somebody is looking: a desktop that was started again is opened again (INV-live-4)
            if !matches!(self.0.revive().await, Status::Ready) {
                return Look::Blind;
            }
            match self.0.look(wait).await {
                Ok(Some(r)) => Look::Now(Raster {
                    w: r.w,
                    h: r.h,
                    stride: r.stride,
                    blue_first: r.blue_first,
                    px: r.px,
                }),
                Ok(None) => Look::Same,
                Err(_) => Look::Blind,
            }
        })
    }
}

/// The video of this computer's screen.
pub struct LocalProducer {
    pub backend: Arc<dyn Backend>,
    pub make: Arc<dyn Make>,
    pub key: i64,
    pub video: Video,
    pub quiet: std::time::Duration,
}

impl LocalProducer {
    pub fn new(backend: Arc<dyn Backend>, make: Arc<dyn Make>, key: i64, video: Video) -> Self {
        Self {
            backend,
            make,
            key,
            video,
            quiet: QUIET,
        }
    }
}

async fn stall_reason(out: &Out, backend: &dyn Backend) -> String {
    if let Some(why) = out.error() {
        return why;
    }
    if let Status::NotReady(n) = backend.peek().await {
        return n.code;
    }
    match backend.live().await {
        Err(Error::NotReady(n)) => n.code,
        _ => "no_picture".to_owned(),
    }
}

impl Producer for LocalProducer {
    fn run(self: Arc<Self>, out: Out) -> BoxFuture<'static, ()> {
        Box::pin(async move {
            self.video.set_error(self.key, None);
            let mut rx = out.subscribe();
            let grab = anybot_stream::run(
                BackendGrab(self.backend.clone()),
                self.make.clone(),
                out.clone(),
            );
            let watch = async {
                let mut told = false;
                loop {
                    let next = tokio::time::timeout(self.quiet, rx.recv()).await;
                    let Ok(next) = next else {
                        if !told {
                            told = true;
                            let why = stall_reason(&out, self.backend.as_ref()).await;
                            self.video.set_error(self.key, Some(why));
                        }
                        continue;
                    };
                    match next {
                        Ok(_) => {
                            told = false;
                            self.video.set_error(self.key, None);
                        }
                        Err(RecvError::Lagged(_)) => out.want_key(),
                        Err(RecvError::Closed) => return,
                    }
                }
            };
            tokio::select! {
                () = grab => {}
                () = watch => {}
            }
        })
    }
}

/// The video of a hand's screen, taken in from the hand's connection.
pub struct HandProducer {
    pub hub: Hub,
    pub id: i64,
    /// Where the hand's reason for having no video is kept.
    pub video: Video,
}

impl Producer for HandProducer {
    fn run(self: Arc<Self>, out: Out) -> BoxFuture<'static, ()> {
        Box::pin(async move {
            let Ok(mut watch) = self.hub.watch(self.id).await else {
                return;
            };
            // Starting a watch already begins the hand's encoder with a key picture.
            let _ = out.take_key();
            loop {
                // a frame, the end of the session, or (after a while) a turn to look at what the viewers want
                let got = tokio::select! {
                    g = watch.next_media() => Some(g),
                    () = tokio::time::sleep(std::time::Duration::from_millis(100)) => None,
                };
                match got {
                    Some(None) => return,
                    Some(Some(frame)) => {
                        if let Some(why) = parse_video_error(&frame) {
                            self.video.set_error(self.id, Some(why));
                        }
                        if let Some((key, unit)) = parse_video(&frame) {
                            self.video.set_error(self.id, None);
                            out.send(Au {
                                data: unit.to_vec(),
                                key,
                                at: Instant::now(),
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
    /// How long the screen may give no picture before the host is told.
    pub quiet: std::time::Duration,
}

/// How long a hand's screen may give no picture before the host is told why there is none.
const QUIET: std::time::Duration = std::time::Duration::from_secs(3);

impl HandVideo {
    pub fn new(backend: Arc<dyn Backend>, encoders: Arc<Encoders>) -> Self {
        Self {
            backend,
            encoders,
            quiet: QUIET,
        }
    }

    /// Encode the screen into binary frames for `out`. What stops the video (no encoder, a screen that cannot be
    /// looked at) is told to the host as a frame that says why, so the page can say it.
    pub async fn send(&self, out: mpsc::Sender<Vec<u8>>) {
        let make = match self.encoders.get().await {
            Ok(m) => m,
            Err(e) => {
                let _ = out.send(video_error_frame(&e.to_string())).await;
                return;
            }
        };
        let video = Out::default();
        let mut rx = video.subscribe();
        let grab = anybot_stream::run(BackendGrab(self.backend.clone()), make, video.clone());
        let forward = async {
            let mut told = false;
            let mut line = Line::new(Instant::now());
            loop {
                let next = tokio::time::timeout(self.quiet, rx.recv()).await;
                let Ok(next) = next else {
                    if !told {
                        told = true;
                        let why = stall_reason(&video, self.backend.as_ref()).await;
                        if out.send(video_error_frame(&why)).await.is_err() {
                            return;
                        }
                    }
                    continue;
                };
                match next {
                    Ok(au) => {
                        told = false;
                        let at = Instant::now();
                        if out.send(video_frame(au.key, &au.data)).await.is_err() {
                            return;
                        }
                        // a slow line to the host takes the next one late
                        line.heard(at.elapsed(), 0.0, Instant::now());
                        video.wants(0, Some(line.step()));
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
    errors: Arc<std::sync::Mutex<std::collections::HashMap<i64, String>>>,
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
            errors: Arc::default(),
        }
    }

    /// Why the screen of the hand `id` has no video (or `None`: it has, or nobody said).
    pub fn error(&self, id: i64) -> Option<String> {
        let errors = self
            .errors
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        errors.get(&id).cloned()
    }

    /// Remember (or forget) why the screen of the hand `id` has no video.
    pub fn set_error(&self, id: i64, why: Option<String>) {
        let mut errors = self
            .errors
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match why {
            Some(w) => errors.insert(id, w),
            None => errors.remove(&id),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anybot_screen::test_support::FakeScreen;

    // FR-scr-14
    #[tokio::test]
    async fn the_hands_encoder_sends_binary_frames_that_start_with_a_key_picture() {
        let dir = anybot_store::scratch::path("server-tests", "video");
        let video = HandVideo::new(Arc::new(FakeScreen::demo()), Arc::new(Encoders::new(&dir)));
        let (tx, mut rx) = mpsc::channel(8);
        let task = tokio::spawn(async move { video.send(tx).await });
        let first = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv()).await;
        let frame = first.ok().flatten().unwrap_or_default();
        assert!(
            matches!(parse_video(&frame), Some((true, unit)) if unit.starts_with(&[0, 0, 0, 1]))
        );
        task.abort();
    }

    /// Remembers what it was asked for.
    struct Asked(std::sync::Mutex<Vec<u32>>);

    impl Make for Asked {
        fn make(
            &self,
            rate: &anybot_stream::Rate,
        ) -> Result<Box<dyn anybot_stream::Encoder>, anybot_stream::Error> {
            self.0.lock().unwrap().push(rate.kbps);
            anybot_stream::Fixed.make(rate)
        }
    }

    // INV-live-8
    #[tokio::test]
    async fn a_hand_whose_line_to_the_host_is_slow_sends_a_smaller_video() {
        let dir = anybot_store::scratch::path("server-tests", "video-slow");
        let asked = Arc::new(Asked(std::sync::Mutex::default()));
        let encoders = Encoders::new(&dir);
        *encoders.made.lock().await = Some(asked.clone());
        let video = HandVideo::new(Arc::new(FakeScreen::demo()), Arc::new(encoders));
        let (tx, mut rx) = mpsc::channel(1);
        let task = tokio::spawn(async move { video.send(tx).await });
        let began = Instant::now();
        while began.elapsed().as_secs() < 8 && asked.0.lock().unwrap().len() < 2 {
            tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
            let _ = rx.recv().await;
        }
        task.abort();
        let asked = asked.0.lock().unwrap();
        assert!(asked.len() > 1 && asked[1] < asked[0], "{asked:?}");
    }

    // FR-scr-24
    #[tokio::test]
    async fn a_hand_that_cannot_look_at_its_screen_tells_the_host_why() {
        let dir = anybot_store::scratch::path("server-tests", "video");
        let fake = FakeScreen::demo();
        fake.set_status(Status::NotReady(anybot_screen::NotReady::new("permission")));
        let mut video = HandVideo::new(Arc::new(fake), Arc::new(Encoders::new(&dir)));
        video.quiet = std::time::Duration::from_millis(150);
        let (tx, mut rx) = mpsc::channel(8);
        let task = tokio::spawn(async move { video.send(tx).await });
        let frame = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv()).await;
        let frame = frame.ok().flatten().unwrap_or_default();
        assert_eq!(parse_video_error(&frame).as_deref(), Some("permission"));
        task.abort();
    }

    // FR-scr-24
    #[tokio::test]
    async fn a_hand_with_no_encoder_says_so_and_the_reason_is_kept_until_a_picture_comes() {
        let dir = anybot_store::scratch::path("server-tests", "video");
        let video = HandVideo::new(
            Arc::new(FakeScreen::demo()),
            Arc::new(Encoders::broken("offline")),
        );
        let (tx, mut rx) = mpsc::channel(8);
        video.send(tx).await;
        let frame = rx.recv().await.unwrap_or_default();
        let why = parse_video_error(&frame).unwrap_or_default();
        assert!(why.contains("offline"), "{why}");
        let shown = Video::new(&dir);
        assert_eq!(shown.error(3), None);
        shown.set_error(3, Some(why));
        assert!(shown.error(3).is_some_and(|w| w.contains("offline")));
        shown.set_error(3, None);
        assert_eq!(shown.error(3), None);
    }

    #[tokio::test]
    async fn a_local_screen_that_stops_giving_pictures_reports_the_error_and_clears_it_on_recovery()
    {
        let dir = anybot_store::scratch::path("server-tests", "local-video-err");
        let fake = FakeScreen::demo();
        fake.set_status(Status::NotReady(anybot_screen::NotReady::new("permission")));
        let video = Video::new(&dir);
        let make = video.encoders.get().await.unwrap();
        let mut prod = LocalProducer::new(Arc::new(fake.clone()), make, 1, video.clone());
        prod.quiet = std::time::Duration::from_millis(80);
        let out = Out::default();
        let task = tokio::spawn(Arc::new(prod).run(out));
        let mut got = None;
        for _ in 0..30 {
            if let Some(err) = video.error(1) {
                got = Some(err);
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        assert_eq!(got.as_deref(), Some("permission"));
        fake.set_status(Status::Ready);
        let mut cleared = false;
        for _ in 0..30 {
            if video.error(1).is_none() {
                cleared = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        task.abort();
        assert!(cleared, "expected error to clear once frames resume");
    }
}
