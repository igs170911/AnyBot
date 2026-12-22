//! One running encoder per screen, shared by everyone looking at it, and stopped when the last
//! viewer leaves (FR-scr-14: nobody watching, nothing is grabbed).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use anybot_tools::BoxFuture;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;

use crate::feed::{Au, Out};

/// What makes the access units of one screen (a loop on this computer, or a hand sending its own).
pub trait Producer: Send + Sync + 'static {
    /// Make access units into `out` until the task is dropped; one that ends is run again while somebody looks.
    fn run(self: Arc<Self>, out: Out) -> BoxFuture<'static, ()>;
}

/// How long after a producer ended (a hand went away) it is started again for those still looking.
const AGAIN: Duration = Duration::from_millis(500);

struct Running {
    out: Out,
    viewers: usize,
    id: u64,
    task: JoinHandle<()>,
}

#[derive(Default)]
struct Inner {
    map: HashMap<i64, Running>,
    next: u64,
}

/// The screens being watched, by an id the caller picks (the machine's).
#[derive(Clone, Default)]
pub struct Streams {
    inner: Arc<Mutex<Inner>>,
}

fn lock(m: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One viewer of a screen. Dropping it is leaving; the last one to leave stops the producer.
pub struct Viewer {
    streams: Streams,
    key: i64,
    id: u64,
    /// This viewer, among all there were.
    who: u64,
    out: Out,
    /// The access units from now on.
    pub rx: broadcast::Receiver<Arc<Au>>,
}

impl Viewer {
    /// Ask for a picture this viewer can start from.
    pub fn want_key(&self) {
        self.out.want_key();
    }

    /// Say which step of [`crate::RATES`] this viewer's line can take.
    pub fn wants(&self, step: usize) {
        self.out.wants(self.who, Some(step));
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        self.out.wants(self.who, None);
        let mut inner = lock(&self.streams.inner);
        let Some(r) = inner.map.get_mut(&self.key).filter(|r| r.id == self.id) else {
            return;
        };
        r.viewers = r.viewers.saturating_sub(1);
        if r.viewers == 0
            && let Some(r) = inner.map.remove(&self.key)
        {
            r.task.abort();
        }
    }
}

impl Streams {
    /// Join the screen `key`, starting its producer (`make` is called then) when nobody watches it yet.
    /// Must be called inside a Tokio runtime.
    pub fn join(&self, key: i64, make: impl FnOnce() -> Arc<dyn Producer>) -> Viewer {
        let mut inner = lock(&self.inner);
        inner.next += 1;
        let fresh = inner.next;
        // a producer that broke (its task panicked) is started again for the next one to come
        if inner.map.get(&key).is_some_and(|r| r.task.is_finished()) {
            inner.map.remove(&key);
        }
        let r = inner.map.entry(key).or_insert_with(|| {
            let out = Out::default();
            let producer = make();
            let to = out.clone();
            Running {
                // those still looking are not left with a picture that stopped (INV-live-2)
                task: tokio::spawn(async move {
                    loop {
                        producer.clone().run(to.clone()).await;
                        tokio::time::sleep(AGAIN).await;
                    }
                }),
                out,
                viewers: 0,
                id: fresh,
            }
        });
        r.viewers += 1;
        // the newcomer needs a picture to start from
        r.out.want_key();
        Viewer {
            streams: self.clone(),
            key,
            id: r.id,
            who: fresh,
            out: r.out.clone(),
            rx: r.out.subscribe(),
        }
    }

    /// How many viewers the screen `key` has.
    pub fn viewers(&self, key: i64) -> usize {
        lock(&self.inner).map.get(&key).map_or(0, |r| r.viewers)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    struct Count(Arc<AtomicUsize>);
    impl Producer for Count {
        fn run(self: Arc<Self>, _: Out) -> BoxFuture<'static, ()> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Box::pin(std::future::pending())
        }
    }

    // FR-scr-14
    #[tokio::test]
    async fn viewers_share_one_producer_and_the_last_to_leave_stops_it() {
        let starts = Arc::new(AtomicUsize::new(0));
        let make = || Arc::new(Count(starts.clone())) as Arc<dyn Producer>;
        let streams = Streams::default();
        let a = streams.join(7, make);
        let b = streams.join(7, make);
        tokio::task::yield_now().await;
        assert_eq!(starts.load(Ordering::SeqCst), 1);
        assert_eq!(streams.viewers(7), 2);
        drop(a);
        assert_eq!(streams.viewers(7), 1);
        drop(b);
        assert_eq!(streams.viewers(7), 0);
        // somebody new starts it again
        let _c = streams.join(7, make);
        tokio::task::yield_now().await;
        assert_eq!(starts.load(Ordering::SeqCst), 2);
    }

    /// Ends at once, like the video of a hand whose connection dropped.
    struct Ends(Arc<AtomicUsize>);
    impl Producer for Ends {
        fn run(self: Arc<Self>, _: Out) -> BoxFuture<'static, ()> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Box::pin(std::future::ready(()))
        }
    }

    // INV-live-2
    #[tokio::test]
    async fn a_producer_that_ends_is_started_again_while_somebody_looks_and_not_after() {
        let starts = Arc::new(AtomicUsize::new(0));
        let streams = Streams::default();
        let a = streams.join(7, || Arc::new(Ends(starts.clone())) as Arc<dyn Producer>);
        tokio::time::sleep(AGAIN * 2 + AGAIN / 2).await;
        assert!(
            starts.load(Ordering::SeqCst) >= 2,
            "it was not started again"
        );
        drop(a);
        let ended = starts.load(Ordering::SeqCst);
        tokio::time::sleep(AGAIN * 2).await;
        assert_eq!(starts.load(Ordering::SeqCst), ended);
    }
}
