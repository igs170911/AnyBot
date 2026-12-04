//! The hand: connect to the host, say who it is, answer beats, run the calls the host sends, come back when the line drops.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use anybot_store::Db;
use anybot_tools::{BoxFuture, Permit, Tool, ToolContext, ToolOutput};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;

use crate::pin::pinned;
use crate::{Caps, JoinError, Link, Msg, Saved, SessionCheck, Timing, next_msg, open, split};

/// What ended a hand's run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// The caller asked it to stop.
    Stopped,
    /// It cannot connect again without the user: the host removed it, changed identity or does not match versions.
    Fatal(JoinError),
}

/// How a hand finds out again what it can do: the screen tool may get ready
/// (a download, a permission) when the host asks it to try again (FR-scr-24).
pub trait Rechecker: Send + Sync {
    /// Try again and say what this machine can do now.
    fn recheck(&self) -> BoxFuture<'_, Caps>;
}

/// A paired computer that runs tools for the host.
pub struct Hand {
    saved: Saved,
    key: String,
    caps: std::sync::Mutex<Caps>,
    rechecker: Option<Arc<dyn Rechecker>>,
    gate: Option<Arc<crate::hand_gate::HandGate>>,
    db: Db,
    tools: HashMap<String, Arc<dyn Tool>>,
    check: SessionCheck,
    timing: Timing,
    dir: std::path::PathBuf,
}

impl std::fmt::Debug for Hand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Hand")
    }
}

/// How a session ended.
enum Over {
    /// The line dropped; connect again.
    Dropped,
    /// Stop asked.
    Stop,
    /// Do not connect again.
    Fatal(JoinError),
}

impl Hand {
    /// A hand with the key it paired for. `tools` must be built with `check`
    /// as their permit check, so nothing runs without the host's permit.
    pub fn new(
        (saved, key, caps): (Saved, String, Caps),
        (db, dir): (Db, std::path::PathBuf),
        tools: Vec<Arc<dyn Tool>>,
        check: SessionCheck,
        timing: Timing,
    ) -> Self {
        let tools = tools
            .into_iter()
            .map(|t| (t.name().to_owned(), t))
            .collect();
        Self {
            saved,
            key,
            caps: std::sync::Mutex::new(caps),
            rechecker: None,
            gate: None,
            db,
            tools,
            check,
            timing,
            dir,
        }
    }

    /// Let the host ask this hand to check again what it can do.
    #[must_use]
    pub fn with_rechecker(mut self, r: Arc<dyn Rechecker>) -> Self {
        self.rechecker = Some(r);
        self
    }

    /// Let this hand's tools ask the host's permission gate through `gate`.
    #[must_use]
    pub fn with_gate(mut self, gate: Arc<crate::hand_gate::HandGate>) -> Self {
        self.gate = Some(gate);
        self
    }

    fn caps(&self) -> Caps {
        self.caps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Check again, remember the answer for the next connection, and send it to the host.
    async fn rechecked(&self, id: String, out: mpsc::Sender<Msg>) {
        let caps = match &self.rechecker {
            Some(r) => r.recheck().await,
            None => self.caps(),
        };
        *self
            .caps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = caps.clone();
        let _ = out.send(Msg::Rechecked { id, caps }).await;
    }

    /// Stay connected until `stop` turns true or the host sends this hand away. Waits 1, 2, 4… seconds (at most 30) between tries (NFR-mach-3).
    pub async fn run(&self, mut stop: watch::Receiver<bool>) -> Ended {
        let mut wait = self.timing.backoff_start;
        loop {
            let began = Instant::now();
            match self.session(&mut stop).await {
                Over::Stop => return Ended::Stopped,
                Over::Fatal(e) => {
                    if e == JoinError::Removed {
                        Saved::forget(&self.dir);
                    }
                    return Ended::Fatal(e);
                }
                Over::Dropped => {}
            }
            // a session that stayed up starts the waits over
            if began.elapsed() > self.timing.dead {
                wait = self.timing.backoff_start;
            }
            tokio::select! {
                () = tokio::time::sleep(wait) => {}
                () = stopped(&mut stop) => return Ended::Stopped,
            }
            wait = (wait * 2).min(self.timing.backoff_max);
        }
    }

    /// One connection, from the hello to the end.
    async fn session(&self, stop: &mut watch::Receiver<bool>) -> Over {
        let config = match pinned(&self.saved.root_pem) {
            Ok(c) => c,
            Err(e) => return Over::Fatal(JoinError::Other(e)),
        };
        let mut link = tokio::select! {
            r = open(&self.saved.host, config) => match r {
                Ok(l) => l,
                Err(JoinError::IdentityChanged) => return Over::Fatal(JoinError::IdentityChanged),
                Err(_) => return Over::Dropped,
            },
            () = stopped(stop) => return Over::Stop,
        };
        let hello = Msg::Hello {
            key: self.key.clone(),
            caps: self.caps(),
        };
        if !link.send(&hello).await {
            return Over::Dropped;
        }
        match next_msg(&mut link).await {
            Ok(Msg::Ready { session_key, .. }) => self.check.begin(session_key),
            Ok(Msg::Rejected {
                reason,
                host_version,
            }) if reason == "update" => {
                return Over::Fatal(JoinError::Update {
                    mine: self.caps().version,
                    host: host_version,
                });
            }
            Ok(Msg::Rejected { .. } | Msg::Removed) => return Over::Fatal(JoinError::Removed),
            _ => return Over::Dropped,
        }
        let over = self.serve(link, stop).await;
        self.check.end();
        over
    }

    /// Answer the host until the line drops.
    async fn serve(&self, mut link: Link, stop: &mut watch::Receiver<bool>) -> Over {
        let (out_tx, mut out_rx) = mpsc::channel::<Msg>(256);
        let mut running: JoinSet<()> = JoinSet::new();
        let mut cancels: HashMap<String, watch::Sender<bool>> = HashMap::new();
        let mut tick = tokio::time::interval(self.timing.beat);
        let mut heard = Instant::now();
        loop {
            tokio::select! {
                frame = link.rx.recv() => {
                    let Some(text) = frame else { return Over::Dropped };
                    heard = Instant::now();
                    match Msg::parse(&text) {
                        Some(Msg::Call { id, tool: name, args, permit, bot_id, thread_id, turn_id, step, call_id, .. }) => {
                            let (cancel_tx, stop_rx) = watch::channel(false);
                            cancels.insert(id.clone(), cancel_tx);
                            let ctx = ToolContext {
                                db: self.db.clone(),
                                bot_id, thread_id, turn_id, step, call_id,
                                stop: stop_rx,
                                permit: Permit::signed(permit),
                            };
                            let tool = self.tools.get(&name).cloned();
                            let gate = self.gate.clone();
                            if let Some(g) = &gate {
                                g.begin(&ctx.call_id, &id, out_tx.clone());
                            }
                            let (out, call_id) = (out_tx.clone(), ctx.call_id.clone());
                            running.spawn(async move {
                                run_call(Call { id, tool, args }, ctx, out).await;
                                if let Some(g) = gate {
                                    g.end(&call_id);
                                }
                            });
                        }
                        Some(Msg::Answer { id, n, allow, why }) => {
                            if let Some(g) = &self.gate {
                                g.answered(&id, n, allow, why);
                            }
                        }
                        Some(Msg::Recheck { id }) => self.rechecked(id, out_tx.clone()).await,
                        Some(Msg::Cancel { id }) => {
                            if let Some(c) = cancels.get(&id) { let _ = c.send(true); }
                        }
                        Some(Msg::Removed) => return Over::Fatal(JoinError::Removed),
                        _ => {}
                    }
                }
                out = out_rx.recv() => {
                    if let Some(msg) = out
                        && !link.send(&msg).await
                    {
                        return Over::Dropped;
                    }
                }
                _ = tick.tick() => {
                    if !link.send(&Msg::Beat).await { return Over::Dropped; }
                }
                () = tokio::time::sleep_until(tokio::time::Instant::from_std(heard + self.timing.dead)) => {
                    return Over::Dropped;
                }
                () = stopped(stop) => return Over::Stop,
            }
        }
    }
}

/// Resolves when stop is asked (or can no longer be asked).
async fn stopped(stop: &mut watch::Receiver<bool>) {
    let _ = stop.wait_for(|v| *v).await;
}

/// One call as the host sent it.
struct Call {
    id: String,
    tool: Option<Arc<dyn Tool>>,
    args: serde_json::Value,
}

/// Run one call and send what came of it, in pieces when it is long; a file that `send_file` stored here goes along first.
async fn run_call(call: Call, ctx: ToolContext, out: mpsc::Sender<Msg>) {
    let db = ctx.db.clone();
    let Call { id, tool, args } = call;
    let mut output = match tool {
        Some(t) => t.run(args, ctx).await,
        None => ToolOutput::error(crate::words::no_such_tool()),
    };
    // a file the tool made on this machine (send_file, a screenshot) goes to the host
    if !output.is_error
        && let Some(detail) = &output.detail
        && detail["kind"] == "file"
        && !crate::hand_file::stream(&db, detail, &id, &out).await
    {
        output = ToolOutput::error(crate::words::file_not_sent());
    }
    let pieces = split(&output.text);
    for (seq, text) in pieces.iter().enumerate() {
        let seq = u32::try_from(seq).unwrap_or(u32::MAX);
        let _ = out
            .send(Msg::Chunk {
                id: id.clone(),
                seq,
                text: text.clone(),
            })
            .await;
    }
    let _ = out
        .send(Msg::Done {
            id,
            is_error: output.is_error,
            detail: output.detail,
            chunks: u32::try_from(pieces.len()).unwrap_or(u32::MAX),
        })
        .await;
}
