//! The running agent programs, one per conversation, and their idle reaper.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use tokio::sync::Mutex as AsyncMutex;
use tokio::time::Instant;

use super::AgentCommand;
use super::handshake::Parked;
use super::live::Live;

/// Idle time after which a program is ended.
pub const DEFAULT_IDLE: Duration = Duration::from_secs(15 * 60);

type Slot = Arc<AsyncMutex<Live>>;

struct Inner {
    idle: Duration,
    slots: Mutex<HashMap<String, Slot>>,
    /// Sessions whose program was ended by a stop, for the next turn to
    /// take back.
    parked: Mutex<HashMap<String, Parked>>,
    /// The `/` commands agents listed, by service and work folder.
    commands: Mutex<HashMap<(String, PathBuf), Vec<AgentCommand>>>,
    reaper: AtomicBool,
}

/// Programs kept between turns. Cheap to clone; all clones share them.
#[derive(Clone)]
pub struct AcpPool(Arc<Inner>);

impl std::fmt::Debug for AcpPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AcpPool")
            .field("idle", &self.0.idle)
            .field("running", &self.len())
            .finish()
    }
}

impl Default for AcpPool {
    fn default() -> Self {
        Self::new(DEFAULT_IDLE)
    }
}

impl AcpPool {
    /// A pool that ends programs after `idle` without use (and a turn that
    /// is silent that long).
    pub fn new(idle: Duration) -> Self {
        Self(Arc::new(Inner {
            idle,
            slots: Mutex::new(HashMap::new()),
            parked: Mutex::new(HashMap::new()),
            commands: Mutex::new(HashMap::new()),
            reaper: AtomicBool::new(false),
        }))
    }

    /// The idle limit.
    pub fn idle(&self) -> Duration {
        self.0.idle
    }

    /// How many programs are kept.
    pub fn len(&self) -> usize {
        self.slots().len()
    }

    /// Whether no program is kept.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn slots(&self) -> MutexGuard<'_, HashMap<String, Slot>> {
        self.0.slots.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn get(&self, key: &str) -> Option<Slot> {
        self.slots().get(key).cloned()
    }

    /// Keep `live` under `key`; starts the reaper the first time.
    pub(super) fn put(&self, key: &str, live: Live) -> Slot {
        let slot = Arc::new(AsyncMutex::new(live));
        self.slots().insert(key.to_owned(), slot.clone());
        if !self.0.reaper.swap(true, Ordering::SeqCst) {
            tokio::spawn(reap(Arc::downgrade(&self.0)));
        }
        slot
    }

    /// Remember a stopped session under `key`.
    pub(super) fn park(&self, key: &str, session: Parked) {
        let mut all = self.0.parked.lock().unwrap_or_else(PoisonError::into_inner);
        all.insert(key.to_owned(), session);
    }

    /// The stopped session of `key`, if there is one (it is forgotten).
    pub(super) fn take_parked(&self, key: &str) -> Option<Parked> {
        let mut all = self.0.parked.lock().unwrap_or_else(PoisonError::into_inner);
        all.remove(key)
    }

    /// The commands the agent `spec` last listed in `cwd`.
    pub(super) fn commands(&self, spec: &str, cwd: &Path) -> Option<Vec<AgentCommand>> {
        let all = self.0.commands.lock();
        let all = all.unwrap_or_else(PoisonError::into_inner);
        all.get(&(spec.to_owned(), cwd.to_path_buf())).cloned()
    }

    pub(super) fn keep_commands(&self, spec: &str, cwd: &Path, list: &[AgentCommand]) {
        let all = self.0.commands.lock();
        let mut all = all.unwrap_or_else(PoisonError::into_inner);
        all.insert((spec.to_owned(), cwd.to_path_buf()), list.to_vec());
    }

    pub(super) fn remove(&self, key: &str) {
        self.slots().remove(key);
    }

    /// End every program now (the server is shutting down).
    pub async fn close_all(&self) {
        let all: Vec<Slot> = self.slots().drain().map(|(_, s)| s).collect();
        for slot in all {
            slot.lock().await.peer.kill().await;
        }
    }

    fn entries(&self) -> Vec<(String, Slot)> {
        self.slots()
            .iter()
            .map(|(k, s)| (k.clone(), s.clone()))
            .collect()
    }
}

/// Ends programs that nobody used for the idle time. Programs in the middle
/// of a turn hold their lock and are skipped.
async fn reap(pool: Weak<Inner>) {
    loop {
        let Some(inner) = pool.upgrade() else { return };
        let pool = AcpPool(inner);
        let idle = pool.idle();
        for (key, slot) in pool.entries() {
            let Ok(mut live) = slot.try_lock() else {
                continue;
            };
            if Instant::now().duration_since(live.last) >= idle || !live.peer.alive() {
                pool.remove(&key);
                live.peer.kill().await;
            }
        }
        let every = (idle / 4).clamp(Duration::from_millis(20), Duration::from_secs(30));
        drop(pool);
        tokio::time::sleep(every).await;
    }
}
