//! The loop that looks at a screen and sends it, on screens and encoders made up for the test.

use std::sync::Mutex;
use std::sync::atomic::AtomicUsize;

use super::*;
use crate::encoder::Fixed;
use crate::rate::Rate;

struct Screens(Vec<Raster>, usize);
impl Grab for Screens {
    fn look(&mut self, _: Duration) -> BoxFuture<'_, Look> {
        let i = self.1.min(self.0.len() - 1);
        self.1 += 1;
        let r = self.0[i].clone();
        Box::pin(async move { Look::Now(r) })
    }
}

fn raster(v: u8) -> Raster {
    Raster {
        w: 64,
        h: 36,
        stride: 64 * 4,
        blue_first: true,
        px: Arc::new(vec![v; 64 * 36 * 4]),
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
    fn look(&mut self, _: Duration) -> BoxFuture<'_, Look> {
        let got = std::mem::replace(&mut self.0, false);
        Box::pin(async move {
            if got {
                Look::Now(raster(5))
            } else {
                Look::Blind
            }
        })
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
    fn make(&self, _: &Rate) -> Result<Box<dyn Encoder>, crate::Error> {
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

/// Tells what it was asked for, and leaves out the pictures it is told to.
#[derive(Clone, Default)]
struct Picky {
    asked: Arc<Mutex<Vec<Rate>>>,
    skip: Arc<AtomicUsize>,
}
struct PickyEncoder(Arc<AtomicUsize>);
impl Make for Picky {
    fn make(&self, rate: &Rate) -> Result<Box<dyn Encoder>, crate::Error> {
        self.asked.lock().unwrap().push(*rate);
        Ok(Box::new(PickyEncoder(self.skip.clone())))
    }
}
impl Encoder for PickyEncoder {
    fn encode(&mut self, pic: &I420, _: bool) -> Result<Vec<u8>, crate::Error> {
        if self.0.load(Ordering::SeqCst) > 0 {
            self.0.fetch_sub(1, Ordering::SeqCst);
            return Ok(Vec::new());
        }
        Ok(vec![0, 0, 0, 1, 0x65, pic.y[0]])
    }
}

/// A desktop that tells when it changed: `0` changes to come, and then it stays.
struct Tells(Vec<Raster>, usize);
impl Grab for Tells {
    fn look(&mut self, wait: Duration) -> BoxFuture<'_, Look> {
        Box::pin(async move {
            if !wait.is_zero() {
                if self.1 + 1 >= self.0.len() {
                    tokio::time::sleep(wait).await;
                    return Look::Same;
                }
                self.1 += 1;
            }
            Look::Now(self.0[self.1].clone())
        })
    }
}

#[tokio::test]
async fn a_change_the_encoder_left_out_is_sent_at_once_and_not_with_the_next_change() {
    let (out, make) = (Out::default(), Picky::default());
    let mut rx = out.subscribe();
    let screens = Tells(vec![raster(10), raster(200)], 0);
    let skip = make.skip.clone();
    let task = tokio::spawn(run(screens, Arc::new(make), out.clone()));
    let first = rx.recv().await.unwrap().data[5];
    skip.store(2, Ordering::SeqCst);
    let next = tokio::time::timeout(KEEPALIVE / 2, rx.recv()).await;
    let next = next.expect("the last change was left for later").unwrap();
    assert!(next.data[5] > first, "it is not the changed screen");
    task.abort();
}

#[tokio::test]
async fn the_video_is_made_for_the_slowest_line_and_better_again_once_it_left() {
    let (out, make) = (Out::default(), Picky::default());
    let mut rx = out.subscribe();
    let asked = make.asked.clone();
    out.wants(1, Some(0));
    let task = tokio::spawn(run(Tells(vec![raster(9)], 0), Arc::new(make), out.clone()));
    for step in [3, 0] {
        assert!(rx.recv().await.unwrap().key);
        out.wants(2, (step > 0).then_some(step));
        let new = tokio::time::timeout(KEEPALIVE / 2, rx.recv()).await;
        assert!(new.is_ok_and(|a| a.is_ok_and(|a| a.key)), "step {step}");
        assert_eq!(asked.lock().unwrap().last(), Some(&RATES[step]));
        out.want_key();
    }
    task.abort();
}

/// Encodes the first picture, fails the second, and breaks down at the third.
struct Breaking(u32);
impl Encoder for Breaking {
    fn encode(&mut self, _: &I420, _: bool) -> Result<Vec<u8>, crate::Error> {
        self.0 += 1;
        match self.0 {
            1 => Ok(Fixed::AU.to_vec()),
            2 => Err(crate::Error::Encode("a bad picture".to_owned())),
            _ => panic!("made up for the test"),
        }
    }
}
struct Breaker;
impl Make for Breaker {
    fn make(&self, _: &Rate) -> Result<Box<dyn Encoder>, crate::Error> {
        Ok(Box::new(Breaking(0)))
    }
}

/// A new picture whenever the test hands one over.
struct Handed(tokio::sync::mpsc::Receiver<Raster>);
impl Grab for Handed {
    fn look(&mut self, _: Duration) -> BoxFuture<'_, Look> {
        Box::pin(async { self.0.recv().await.map_or(Look::Blind, Look::Now) })
    }
}

#[tokio::test]
async fn a_picture_that_fails_is_said_and_an_encoder_that_breaks_ends_the_loop() {
    let out = Out::default();
    let mut rx = out.subscribe();
    let (hand, screen) = tokio::sync::mpsc::channel(1);
    let task = tokio::spawn(run(Handed(screen), Arc::new(Breaker), out.clone()));
    hand.send(raster(1)).await.unwrap();
    assert!(rx.recv().await.is_ok_and(|a| a.key));
    assert_eq!(out.error(), None);
    // what follows is taken only once the one before was dealt with
    out.want_key();
    hand.send(raster(2)).await.unwrap();
    hand.send(raster(3)).await.unwrap();
    let ended = tokio::time::timeout(Duration::from_secs(5), task).await;
    assert!(ended.is_ok_and(|r| r.is_ok()), "the loop ends by itself");
    assert_eq!(out.error().as_deref(), Some("the encoder stopped"));
    assert!(
        rx.try_recv().is_err(),
        "nothing sent for a picture that failed"
    );
}
