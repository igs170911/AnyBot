//! The live video of THIS computer's real screen: how many pictures a second it gives and how big they are.
//! It only looks (no mouse, no keyboard) but needs the real desktop and Cisco's library (downloaded once), so it
//! is `#[ignore]`d. Run it by hand from a terminal of the desktop:
//!
//! `cargo test -p anybot-server --test video_real --release -- --ignored --nocapture`

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anybot_screen::{Backend, Provision, Status, opener, pinned};
use anybot_stream::{CiscoMaker, Grab, Look, Out, Raster};
use anybot_tools::BoxFuture;

struct Real(Arc<dyn Backend>);

impl Grab for Real {
    fn look(&mut self, wait: Duration) -> BoxFuture<'_, Look> {
        Box::pin(async move {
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

fn here() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target")
}

#[tokio::test]
#[ignore = "looks at the real screen and downloads Cisco's library; run by hand from a desktop terminal"]
async fn the_real_screen_is_encoded_and_the_pictures_a_second_are_counted() {
    let data = here().join("real-screen-data");
    let exe = Provision::new(data.join("tools"), None, pinned())
        .ensure()
        .await
        .unwrap();
    let backend = opener()(exe).unwrap();
    assert_eq!(backend.status().await, Status::Ready);
    let lib = anybot_stream::Provision::new(data.join("tools"))
        .ensure()
        .await
        .unwrap();
    let out = Out::default();
    let mut rx = out.subscribe();
    let task = tokio::spawn(anybot_stream::run(
        Real(backend),
        Arc::new(CiscoMaker::new(lib)),
        out.clone(),
    ));
    let (mut n, mut bytes, mut keys) = (0u32, 0usize, 0u32);
    let end = Instant::now() + Duration::from_secs(8);
    while Instant::now() < end {
        if let Ok(Ok(au)) = tokio::time::timeout(Duration::from_secs(2), rx.recv()).await {
            n += 1;
            bytes += au.data.len();
            keys += u32::from(au.key);
        }
    }
    task.abort();
    eprintln!(
        "real screen: {n} pictures in 8 s ({:.1} a second), {} KB, {keys} key pictures",
        f64::from(n) / 8.0,
        bytes / 1024
    );
}
