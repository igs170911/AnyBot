//! The hand: connect to the host, say who it is, answer beats, run the calls the host sends, come back when the line drops.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use anybot_core::SandboxRules;
use anybot_store::Db;
use anybot_tools::{BoxFuture, Permit, Tool, ToolContext, ToolOutput};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;

use crate::job_cursor::JobCursor;
use crate::pin::pinned;
use crate::{Asker, HandRules};
use crate::{Caps, JoinError, Link, Msg, Saved, SessionCheck, Timing, next_msg, open, split};

/// What ended a hand's run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// The caller asked it to stop.
    Stopped,
    /// It cannot connect again without the user: the host removed it, changed identity or does not match versions.
    Fatal(JoinError),
    /// It put the host's version in place (FR-set-27): start the program again.
    Updated(String),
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
    caps: Arc<std::sync::Mutex<Caps>>,
    rechecker: Option<Arc<dyn Rechecker>>,
    pub(crate) self_update: Option<Arc<dyn crate::SelfUpdate>>,
    live: Option<Arc<dyn crate::LiveScreen>>,
    live_tab: Option<Arc<dyn crate::LiveBrowser>>,
    db: Db,
    tools: HashMap<String, Arc<dyn Tool>>,
    check: SessionCheck,
    asker: Asker,
    rules: Arc<HandRules>,
    job_cursor: Arc<JobCursor>,
    born_ms: i64,
    timing: Timing,
    dir: std::path::PathBuf,
}

impl std::fmt::Debug for Hand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Hand")
    }
}

/// How a session ended.
pub(crate) enum Over {
    /// The line dropped; connect again.
    Dropped,
    /// Stop asked.
    Stop,
    /// Do not connect again.
    Fatal(JoinError),
    /// The update is in place.
    Updated(String),
}

impl Hand {
    /// A hand with the key it paired for. `tools` must be built with `check`
    /// as their permit check, so nothing runs without the host's permit, and
    /// the tools that ask the host (`asker`) must be the ones of this hand.
    pub fn new(
        (saved, key, caps): (Saved, String, Caps),
        (db, dir): (Db, std::path::PathBuf),
        tools: Vec<Arc<dyn Tool>>,
        (check, asker, rules): (SessionCheck, Asker, Arc<HandRules>),
        timing: Timing,
    ) -> Self {
        let tools = tools
            .into_iter()
            .map(|t| (t.name().to_owned(), t))
            .collect();
        Self {
            job_cursor: Arc::new(JobCursor::load(&dir, &saved)),
            born_ms: crate::now_ms(),
            saved,
            key,
            caps: Arc::new(std::sync::Mutex::new(caps)),
            rechecker: None,
            self_update: None,
            live: None,
            live_tab: None,
            db,
            tools,
            check,
            asker,
            rules,
            timing,
            dir,
        }
    }

    /// Stay connected until `stop` turns true or the host sends this hand away. Waits 1, 2, 4… seconds (at most 30) between tries (NFR-mach-3).
    pub async fn run(&self, mut stop: watch::Receiver<bool>) -> Ended {
        let mut wait = self.timing.backoff_start;
        self.end_lost_jobs().await;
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
                Over::Updated(v) => return Ended::Updated(v),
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

    /// The background commands of an earlier run of this program ended with it: write that down, so the host hears.
    async fn end_lost_jobs(&self) {
        self.job_cursor
            .begin_at(self.db.tail_seq().await.unwrap_or(0));
        for started in self.db.unended_jobs(self.born_ms).await.unwrap_or_default() {
            if let Err(e) = self.db.end_lost_job(&started).await {
                eprintln!("could not write that a background command ended: {e}");
            }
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
            Ok(Msg::Update { list, sig, size }) => {
                return self.take_update(&mut link, list, sig, size).await;
            }
            _ => return Over::Dropped,
        }
        let over = self.serve(link, stop).await;
        self.asker.end();
        self.check.end();
        over
    }

    /// Let the host ask this hand to check again what it can do.
    #[must_use]
    pub fn with_rechecker(mut self, r: Arc<dyn Rechecker>) -> Self {
        self.rechecker = Some(r);
        self
    }

    /// Let this hand update itself when the host says so (FR-set-27); it then reports that it can.
    #[must_use]
    pub fn with_self_update(mut self, u: Arc<dyn crate::SelfUpdate>) -> Self {
        self.caps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .updates = true;
        self.self_update = Some(u);
        self
    }

    /// Let the host watch this hand's screen and give it the person's input.
    #[must_use]
    pub fn with_live(mut self, live: Arc<dyn crate::LiveScreen>) -> Self {
        self.live = Some(live);
        self
    }

    /// Let the host watch the tabs of this hand's browser and give them the person's input.
    #[must_use]
    pub fn with_live_browser(mut self, live: Arc<dyn crate::LiveBrowser>) -> Self {
        self.live_tab = Some(live);
        self
    }

    fn caps(&self) -> Caps {
        self.caps
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Check again in the background, remember the answer for the next connection, and send it to the host.
    fn spawn_recheck(&self, id: String, out: mpsc::Sender<Msg>, running: &mut JoinSet<()>) {
        let rechecker = self.rechecker.clone();
        let caps_lock = self.caps.clone();
        running.spawn(async move {
            let caps = match rechecker {
                Some(r) => r.recheck().await,
                None => caps_lock
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone(),
            };
            *caps_lock
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = caps.clone();
            let _ = out.send(Msg::Rechecked { id, caps }).await;
        });
    }

    /// Answer the host until the line drops.
    async fn serve(&self, mut link: Link, stop: &mut watch::Receiver<bool>) -> Over {
        let (out_tx, mut out_rx) = mpsc::channel::<Msg>(256);
        self.asker.begin(out_tx.clone());
        let mut running: JoinSet<()> = JoinSet::new();
        // the pictures of the screen and the tabs, while the host says someone watches
        let mut watching = crate::live::Watching::default();
        let mut inputs = crate::inputs::Inputs::default();
        let media = link.media_tx.clone();
        let from = self.db.tail_seq().await.unwrap_or(0);
        running.spawn(crate::progress::forward_from(
            self.db.clone(),
            self.asker.clone(),
            out_tx.clone(),
            from,
            self.job_cursor.clone(),
        ));
        let mut cancels: HashMap<String, watch::Sender<bool>> = HashMap::new();
        let mut tick = tokio::time::interval(self.timing.beat);
        let mut heard = Instant::now();
        loop {
            tokio::select! {
                frame = link.rx.recv() => {
                    let Some(text) = frame else { return Over::Dropped };
                    heard = Instant::now();
                    match Msg::parse(&text) {
                        Some(call @ Msg::Call { .. }) => {
                            self.begin_call(call, &out_tx, &mut running, &mut cancels);
                        }
                        Some(Msg::Recheck { id }) => {
                            self.spawn_recheck(id, out_tx.clone(), &mut running);
                        }
                        Some(Msg::Cancel { id }) => {
                            if let Some(c) = cancels.get(&id) { let _ = c.send(true); }
                        }
                        Some(Msg::Watch { on, thread }) => {
                            let sinks = crate::live::Sinks { out: &out_tx, media: &media };
                            watching.set((on, thread), (&self.live, &self.live_tab), &sinks);
                        }
                        Some(Msg::Input { input, thread }) => {
                            inputs.give(input, thread, (&self.live, &self.live_tab), &mut running);
                        }
                        Some(Msg::JobSeen { seq }) => self.job_cursor.saw(seq),
                        Some(Msg::Answer { req, body }) => self.asker.answered(req, body),
                        Some(Msg::Bots { alive }) => {
                            if let Some(tab) = self.live_tab.clone() {
                                running.spawn(async move { tab.keep_bots(alive).await });
                            }
                        }
                        Some(Msg::TurnEnded { bot_id, thread_id, turn_id }) => {
                            self.turn_ended(bot_id, thread_id, turn_id);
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

impl Hand {
    /// Tell the tools that a turn is over. It goes on by itself: a line that drops meanwhile leaves nothing open.
    fn turn_ended(&self, bot: i64, thread: i64, turn: i64) {
        for tool in self.tools.values() {
            let tool = tool.clone();
            tokio::spawn(async move { tool.turn_ended(bot, thread, turn).await });
        }
    }

    /// Start the call `msg` (a [`Msg::Call`]): its tool runs with the permit and the sandbox rules the host sent.
    fn begin_call(
        &self,
        msg: Msg,
        out: &mpsc::Sender<Msg>,
        running: &mut JoinSet<()>,
        cancels: &mut HashMap<String, watch::Sender<bool>>,
    ) {
        let Msg::Call {
            id,
            tool: name,
            args,
            permit,
            bot_id,
            thread_id,
            turn_id,
            step,
            call_id,
            deny_read,
            deny_write,
            sees,
        } = msg
        else {
            return;
        };
        let (cancel_tx, stop) = watch::channel(false);
        cancels.insert(id.clone(), cancel_tx);
        let ctx = ToolContext {
            db: self.db.clone(),
            bot_id,
            thread_id,
            turn_id,
            step,
            call_id,
            stop,
            permit: Permit::signed(permit),
            sees,
            more: None,
        };
        self.asker.track(&ctx.call_id, &id);
        let tool = self.tools.get(&name).cloned();
        let wires = (out.clone(), self.asker.clone());
        let (rules, home) = (self.rules.clone(), std::env::home_dir().unwrap_or_default());
        running.spawn(async move {
            let work = anybot_tools::paths::work_dir(&ctx.db, bot_id, None, &home).await;
            let sent = SandboxRules {
                deny_read,
                deny_write,
            };
            rules.set(bot_id, &sent, &work);
            run_call(Call { id, tool, args }, ctx, wires).await;
        });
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
async fn run_call(call: Call, ctx: ToolContext, (out, asker): (mpsc::Sender<Msg>, Asker)) {
    let (db, call_id) = (ctx.db.clone(), ctx.call_id.clone());
    let Call { id, tool, args, .. } = call;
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
    // the last lines of output go before the end of the call
    crate::progress::flush(&db, &asker).await;
    asker.untrack(&call_id);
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
