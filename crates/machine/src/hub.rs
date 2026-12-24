//! The host's side: who is connected, the pairing and the handshake, the heartbeat.

mod asked;
mod bots;
mod call;
mod jobs;
mod recheck;
mod watch;

pub use watch::LiveWatch;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use anybot_store::{Db, PairError, hash_text};
use anybot_tools::{Closed, Fills, Gate, NoFills, NoGate, PermitCheck, PostCheck};
use rand_core::{OsRng, RngCore};
use tokio::sync::{Notify, broadcast, mpsc};

use crate::pin::fingerprint;
use crate::{Caps, Link, Msg, compatible};

/// How long a new connection may take to say who it is.
const FIRST_WAIT: Duration = Duration::from_secs(10);

/// Heartbeat and reconnect times (FR-mach-7, NFR-mach-3); tests shorten them.
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// How often each side sends a beat.
    pub beat: Duration,
    /// How long without a beat before the other side counts as gone.
    pub dead: Duration,
    /// The first wait before a hand connects again; it doubles each time.
    pub backoff_start: Duration,
    /// The longest wait.
    pub backoff_max: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            beat: Duration::from_secs(10),
            dead: Duration::from_secs(30),
            backoff_start: Duration::from_secs(1),
            backoff_max: Duration::from_secs(30),
        }
    }
}

/// Who the host is, for a hand that pairs.
#[derive(Debug, Clone)]
pub struct Identity {
    /// The authority that signs the host's certificate, PEM.
    pub root_pem: String,
    /// The host's name.
    pub name: String,
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Now, in milliseconds since the Unix epoch.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// A random 256-bit value as hex.
pub(crate) fn random_hex() -> String {
    let mut b = [0u8; 32];
    OsRng.fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// One connected hand.
pub(crate) struct Live {
    pub id: i64,
    pub name: String,
    pub key: String,
    /// What to send to the hand.
    pub out: mpsc::Sender<Msg>,
    pub beat: Mutex<Instant>,
    pub caps: Caps,
    /// Pulled to end the session (the machine was removed).
    pub kick: Notify,
    /// Pulled to drop the connection so the hand says hello again (to update, FR-set-27).
    pub again: Notify,
    pub calls: crate::calls::Pending,
    /// What pages watch of the hand: its screen (`None`) and the tab of a conversation (`Some`).
    pub feeds: Mutex<HashMap<Option<i64>, watch::Feed>>,
}

pub(crate) struct Inner {
    pub db: Db,
    pub check: Arc<dyn PermitCheck>,
    pub timing: Timing,
    /// Judges what a hand asks about (FR-mach-23).
    pub gate: Mutex<Arc<dyn Gate>>,
    /// Where the secrets a hand fills come from (FR-sec-18).
    pub fills: Mutex<Arc<dyn Fills>>,
    /// Reads the words a hand's browser is about to send (FR-br-19).
    pub post_check: Mutex<Option<Arc<dyn PostCheck>>>,
    /// What each hand is told to keep closed to its commands (FR-files-6).
    pub closed: Mutex<Option<Arc<dyn Closed>>>,
    pub live: Mutex<HashMap<i64, Arc<Live>>>,
    pub changes: broadcast::Sender<i64>,
    /// Where the programs of an update come from (FR-set-27).
    pub update_source: Mutex<Option<Arc<dyn crate::UpdateSource>>>,
    /// The machines that update at their next hello.
    pub wanted: Mutex<std::collections::HashSet<i64>>,
    /// One background command event of a hand is written at a time ([`jobs::deliver`]).
    pub job_log: tokio::sync::Mutex<()>,
}

/// The connected hands. Cheap to clone.
#[derive(Clone)]
pub struct Hub {
    pub(crate) inner: Arc<Inner>,
}

impl std::fmt::Debug for Hub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Hub")
    }
}

impl Hub {
    /// A hub for the machines of `db`; every call goes through `check` (the gate's permit check) before it leaves for a hand.
    pub fn new(db: Db, check: Arc<dyn PermitCheck>, timing: Timing) -> Self {
        Self {
            inner: Arc::new(Inner {
                db,
                check,
                timing,
                gate: Mutex::new(Arc::new(NoGate)),
                fills: Mutex::new(Arc::new(NoFills)),
                closed: Mutex::new(None),
                post_check: Mutex::new(None),
                live: Mutex::default(),
                changes: broadcast::channel(64).0,
                update_source: Mutex::new(None),
                wanted: Mutex::default(),
                job_log: tokio::sync::Mutex::default(),
            }),
        }
    }

    /// Let hands ask `gate` about the steps of their tools (a page to open, a secret to fill).
    #[must_use]
    pub fn with_gate(self, gate: Arc<dyn Gate>) -> Self {
        *lock(&self.inner.gate) = gate;
        self
    }

    /// Let hands ask for the secrets `fills` holds.
    #[must_use]
    pub fn with_fills(self, fills: Arc<dyn Fills>) -> Self {
        *lock(&self.inner.fills) = fills;
        self
    }

    /// Let hands have the words they are about to send read by `check`, as the host's own browser does.
    pub fn set_post_check(&self, check: Arc<dyn PostCheck>) {
        *lock(&self.inner.post_check) = Some(check);
    }

    /// Send the sandbox rules `closed` knows with every call to a hand.
    #[must_use]
    pub fn with_closed(self, closed: Arc<dyn Closed>) -> Self {
        *lock(&self.inner.closed) = Some(closed);
        self
    }

    /// The machine ids that go online or offline, as they happen.
    pub fn changes(&self) -> broadcast::Receiver<i64> {
        self.inner.changes.subscribe()
    }

    /// The timing in use.
    pub fn timing(&self) -> Timing {
        self.inner.timing
    }

    /// Whether the hand `id` is connected and has sent a beat lately (FR-mach-7).
    pub fn is_online(&self, id: i64) -> bool {
        let live = lock(&self.inner.live);
        live.get(&id)
            .is_some_and(|l| lock(&l.beat).elapsed() < self.inner.timing.dead)
    }

    /// Tell everyone watching that machine `id` changed (renamed, removed…).
    pub fn changed(&self, id: i64) -> bool {
        self.inner.changes.send(id).is_ok()
    }

    /// What the connected hand `id` reported when it connected.
    pub fn caps_of(&self, id: i64) -> Option<Caps> {
        lock(&self.inner.live).get(&id).map(|l| l.caps.clone())
    }

    /// The name of the connected hand `id`.
    pub fn name_of(&self, id: i64) -> Option<String> {
        lock(&self.inner.live).get(&id).map(|l| l.name.clone())
    }

    /// Send `msg` to the connected hand `id`; `false` when it is not connected.
    pub async fn send_to(&self, id: i64, msg: Msg) -> bool {
        let out = lock(&self.inner.live).get(&id).map(|l| l.out.clone());
        match out {
            Some(out) => out.send(msg).await.is_ok(),
            None => false,
        }
    }

    /// The ids of the hands that are online.
    pub fn online(&self) -> Vec<i64> {
        let ids: Vec<i64> = lock(&self.inner.live).keys().copied().collect();
        ids.into_iter().filter(|id| self.is_online(*id)).collect()
    }

    /// End the session of `id` now, telling the hand it was removed (FR-mach-9).
    pub fn remove(&self, id: i64) {
        let live = lock(&self.inner.live).get(&id).cloned();
        if let Some(l) = live {
            l.kick.notify_one();
        }
    }

    /// Serve one connection until it ends: a hand pairing, or a paired hand staying connected.
    pub async fn serve(&self, mut link: Link, host: Identity) {
        let first = tokio::time::timeout(FIRST_WAIT, link.rx.recv()).await;
        let Ok(Some(text)) = first else { return };
        match Msg::parse(&text) {
            Some(Msg::Pair { code, name, caps }) => {
                self.pairing(&link, &host, code, name, caps).await;
            }
            Some(Msg::Hello { key, caps }) => self.session(link, caps, key, &host).await,
            _ => {}
        }
    }

    async fn pairing(&self, link: &Link, host: &Identity, code: String, name: String, caps: Caps) {
        let host_version = env!("CARGO_PKG_VERSION").to_owned();
        if !compatible(caps.protocol) {
            link.send(&Msg::Rejected {
                reason: "update".into(),
                host_version,
            })
            .await;
            return;
        }
        let db = &self.inner.db;
        let taken = db.take_pair_code(&code, now_ms()).await;
        let reply = match taken {
            Ok(Ok(())) => self.add(host, name, &caps).await,
            Ok(Err(why)) => Msg::PairFailed {
                reason: match why {
                    PairError::Closed => "closed",
                    PairError::Wrong => "wrong",
                }
                .to_owned(),
            },
            Err(_) => Msg::PairFailed {
                reason: "closed".into(),
            },
        };
        link.send(&reply).await;
        let _ = self.inner.changes.send(0);
    }

    /// The new machine, as the message that tells the hand.
    async fn add(&self, host: &Identity, name: String, caps: &Caps) -> Msg {
        let key = random_hex();
        let taken: Vec<String> = match self.inner.db.list_machines().await {
            Ok(all) => all.into_iter().map(|m| m.name).collect(),
            Err(_) => Vec::new(),
        };
        let mut shown = name.trim().to_owned();
        if shown.is_empty() {
            shown = "machine".to_owned();
        }
        let base = shown.clone();
        let mut n = 2;
        while taken.contains(&shown) {
            shown = format!("{base} {n}");
            n += 1;
        }
        let added = self
            .inner
            .db
            .add_machine(
                shown,
                hash_text(&key),
                fingerprint(&host.root_pem),
                caps.to_json(),
                caps.version.clone(),
            )
            .await;
        match added {
            Ok(id) => Msg::Paired {
                machine_id: id,
                key,
                root_pem: host.root_pem.clone(),
                host_name: host.name.clone(),
            },
            Err(_) => Msg::PairFailed {
                reason: "closed".into(),
            },
        }
    }

    async fn session(&self, mut link: Link, caps: Caps, key: String, host: &Identity) {
        let db = &self.inner.db;
        let found = db.machine_by_key(&hash_text(&key)).await;
        let Ok(Some(machine)) = found else {
            link.send(&Msg::Rejected {
                reason: "unknown_key".into(),
                host_version: env!("CARGO_PKG_VERSION").to_owned(),
            })
            .await;
            return;
        };
        let ok = compatible(caps.protocol);
        let _ = db
            .set_machine_caps(machine.id, caps.to_json(), caps.version.clone(), !ok)
            .await;
        // asked to update: before the versions are compared, so an old hand updates too (FR-set-27)
        if self.offer_update(&mut link, machine.id, &caps).await {
            return;
        }
        if !ok {
            link.send(&Msg::Rejected {
                reason: "update".into(),
                host_version: env!("CARGO_PKG_VERSION").to_owned(),
            })
            .await;
            let _ = self.inner.changes.send(machine.id);
            return;
        }
        let (out, out_rx) = mpsc::channel(256);
        let live = Arc::new(Live {
            id: machine.id,
            name: machine.name.clone(),
            key: random_hex(),
            out,
            beat: Mutex::new(Instant::now()),
            caps,
            kick: Notify::new(),
            again: Notify::new(),
            calls: crate::calls::Pending::default(),
            feeds: Mutex::default(),
        });
        let ready = Msg::Ready {
            machine_id: machine.id,
            name: machine.name,
            session_key: live.key.clone(),
        };
        if !link.send(&ready).await {
            return;
        }
        let _ = host;
        let old = lock(&self.inner.live).insert(machine.id, live.clone());
        if let Some(old) = old {
            old.kick.notify_one();
        }
        let _ = db.touch_machine(machine.id, now_ms()).await;
        let _ = self.inner.changes.send(machine.id);
        self.send_bots_to(&live.out).await;
        // Pairing does not wait for the screen driver check; warm it up in the background once online.
        if live.caps.screen
            && live
                .caps
                .screen_state
                .as_ref()
                .is_some_and(|s| !s.ready && s.code == "not_checked")
        {
            let hub = self.clone();
            let id = machine.id;
            tokio::spawn(async move {
                let _ = hub.recheck(id).await;
            });
        }
        self.run(&live, &mut link, out_rx).await;
        {
            let mut map = lock(&self.inner.live);
            if map.get(&machine.id).is_some_and(|l| Arc::ptr_eq(l, &live)) {
                map.remove(&machine.id);
            }
        }
        live.calls.fail_all();
        // whoever watches is told that nothing more comes, and starts again (INV-live-2)
        lock(&live.feeds).clear();
        let _ = self.inner.changes.send(machine.id);
    }

    /// The session's loop: frames in, calls out, beats both ways.
    async fn run(&self, live: &Arc<Live>, link: &mut Link, mut out_rx: mpsc::Receiver<Msg>) {
        let timing = self.inner.timing;
        let mut tick = tokio::time::interval(timing.beat);
        loop {
            let silent = *lock(&live.beat) + timing.dead;
            tokio::select! {
                frame = link.rx.recv() => {
                    let Some(text) = frame else { return };
                    match Msg::parse(&text) {
                        Some(Msg::Beat) => {
                            *lock(&live.beat) = Instant::now();
                            let _ = self.inner.db.touch_machine(live.id, now_ms()).await;
                        }
                        Some(Msg::Stream { id, kind, data }) if watch::is_live(&kind) => {
                            watch::deliver(live, &id, &kind, data);
                        }
                        Some(Msg::Stream { id, kind, data }) if kind == crate::proto::JOB_EVENT => {
                            if let Some(seq) = jobs::deliver(&self.inner, live.id, &id, &data).await
                                && !link.send(&Msg::JobSeen { seq }).await
                            {
                                return;
                            }
                        }
                        Some(other) => live.calls.route(other),
                        None => {}
                    }
                }
                Some(video) = link.media_rx.recv() => watch::deliver_media(live, video),
                _ = tick.tick() => {
                    if !link.send(&Msg::Beat).await { return; }
                }
                out = out_rx.recv() => {
                    let Some(msg) = out else { return };
                    if !link.send(&msg).await { return; }
                }
                () = tokio::time::sleep_until(tokio::time::Instant::from_std(silent)) => return,
                () = live.kick.notified() => {
                    link.send(&Msg::Removed).await;
                    return;
                }
                () = live.again.notified() => return,
            }
        }
    }
}
