//! Running commands and terminals: the ones moved to the background are kept per Bot.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use tokio::sync::watch;

use super::pty::Pty;

/// Most background commands one Bot may have at once (FR-files-12).
pub const MAX_BACKGROUND: usize = 8;
/// How long a finished background command can still be asked about (FR-files-13).
const KEEP_FINISHED: Duration = Duration::from_secs(600);
/// Most bytes of live output kept in memory per command.
const MAX_LIVE: usize = 10 * 1024 * 1024;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The output of a command so far; the newest part when it is too long.
#[derive(Default)]
pub struct OutBuf {
    text: Mutex<String>,
}

impl OutBuf {
    pub fn push(&self, chunk: &str) {
        let mut t = lock(&self.text);
        t.push_str(chunk);
        if t.len() > MAX_LIVE {
            let mut cut = t.len() - MAX_LIVE;
            while !t.is_char_boundary(cut) {
                cut += 1;
            }
            t.drain(..cut);
        }
    }

    pub fn snapshot(&self) -> String {
        lock(&self.text).clone()
    }
}

/// What the command shows: lines of text, or the screen of a terminal.
pub enum Screen {
    Pipe(OutBuf),
    Pty(Pty),
}

/// One command that is running or has run.
pub struct Job {
    pub id: u32,
    pub bot_id: i64,
    /// The command as written (placeholders, not secrets).
    pub command: String,
    pub screen: Screen,
    pgid: i32,
    /// `Some(code)` once it ended (`-1` when a signal ended it).
    pub exit: watch::Receiver<Option<i32>>,
    background: AtomicBool,
    finished: Mutex<Option<Instant>>,
    /// When it started.
    pub began: Instant,
    /// Who ended it, if someone did: `user` or `bot`.
    stopped_by: Mutex<Option<&'static str>>,
}

impl Job {
    pub fn new(
        id: u32,
        bot_id: i64,
        command: String,
        screen: Screen,
        pgid: i32,
        exit: watch::Receiver<Option<i32>>,
    ) -> Self {
        Self {
            id,
            bot_id,
            command,
            screen,
            pgid,
            exit,
            background: AtomicBool::new(false),
            finished: Mutex::new(None),
            began: Instant::now(),
            stopped_by: Mutex::new(None),
        }
    }

    /// Note who ended it (`user` or `bot`), before it is killed.
    pub fn mark_stopped(&self, by: &'static str) {
        lock(&self.stopped_by).get_or_insert(by);
    }

    /// Who ended it, if someone did.
    pub fn stopped_by(&self) -> Option<&'static str> {
        *lock(&self.stopped_by)
    }

    /// The text the command shows now (output so far, or the screen).
    pub fn text(&self) -> String {
        match &self.screen {
            Screen::Pipe(b) => b.snapshot(),
            Screen::Pty(p) => p.screen_text(),
        }
    }

    /// The process group the command runs in.
    pub fn pgid(&self) -> i32 {
        self.pgid
    }

    pub fn exit_code(&self) -> Option<i32> {
        *self.exit.borrow()
    }

    /// End the command and everything it started (FR-files-4).
    pub fn kill(&self) {
        if self.pgid > 0 {
            let _ = killpg(Pid::from_raw(self.pgid), Signal::SIGKILL);
        }
    }

    pub fn is_background(&self) -> bool {
        self.background.load(Ordering::Relaxed)
    }

    /// Note when it ended, for [`KEEP_FINISHED`].
    pub fn mark_finished(&self) {
        let mut f = lock(&self.finished);
        if f.is_none() {
            *f = Some(Instant::now());
        }
    }

    /// Wait until it ends, at most `limit`. `true` when it ended.
    pub async fn wait_end(&self, limit: Duration) -> bool {
        let mut rx = self.exit.clone();
        tokio::time::timeout(limit, rx.wait_for(Option::is_some))
            .await
            .is_ok()
    }
}

#[derive(Default)]
struct Inner {
    next: HashMap<i64, u32>,
    jobs: Vec<Arc<Job>>,
}

/// All commands of all Bots.
#[derive(Default)]
pub struct Jobs {
    inner: Mutex<Inner>,
}

impl Jobs {
    /// The id the next command of `bot_id` gets.
    pub fn next_id(&self, bot_id: i64) -> u32 {
        let mut i = lock(&self.inner);
        let n = i.next.entry(bot_id).or_insert(0);
        *n += 1;
        *n
    }

    pub fn add(&self, job: Arc<Job>) {
        lock(&self.inner).jobs.push(job);
    }

    pub fn remove(&self, job: &Job) {
        lock(&self.inner)
            .jobs
            .retain(|j| !(j.bot_id == job.bot_id && j.id == job.id));
    }

    /// Forget the background commands that ended long ago.
    fn sweep(i: &mut Inner) {
        i.jobs.retain(|j| {
            if j.exit_code().is_some() {
                j.mark_finished();
            }
            let Some(t) = *lock(&j.finished) else {
                return true;
            };
            t.elapsed() < KEEP_FINISHED
        });
    }

    /// The command `id` of `bot_id`, if it is still known.
    pub fn get(&self, bot_id: i64, id: u32) -> Option<Arc<Job>> {
        let mut i = lock(&self.inner);
        Self::sweep(&mut i);
        i.jobs
            .iter()
            .find(|j| j.bot_id == bot_id && j.id == id && j.is_background())
            .cloned()
    }

    /// The background commands of `bot_id`, oldest first.
    pub fn list(&self, bot_id: i64) -> Vec<Arc<Job>> {
        let mut i = lock(&self.inner);
        Self::sweep(&mut i);
        i.jobs
            .iter()
            .filter(|j| j.bot_id == bot_id && j.is_background())
            .cloned()
            .collect()
    }

    /// How many background commands of `bot_id` are still running.
    pub fn running_in_background(&self, bot_id: i64) -> usize {
        self.list(bot_id)
            .iter()
            .filter(|j| j.exit_code().is_none())
            .count()
    }

    /// Make `job` a background command (the caller checked the limit).
    pub fn move_to_background(&self, job: &Arc<Job>) {
        job.background.store(true, Ordering::Relaxed);
        if job.exit_code().is_some() {
            *lock(&job.finished) = Some(Instant::now());
        }
    }

    /// End every background command of `bot_id`; how many were running.
    pub fn stop_all(&self, bot_id: i64) -> usize {
        let jobs = self.list(bot_id);
        let running: Vec<_> = jobs.iter().filter(|j| j.exit_code().is_none()).collect();
        for j in &running {
            j.mark_stopped("user");
            j.kill();
        }
        running.len()
    }

    /// End the terminals of `bot_id` (the user pressed stop, FR-files-14).
    pub fn stop_terminals(&self, bot_id: i64) {
        for j in self.list(bot_id) {
            if matches!(j.screen, Screen::Pty(_)) && j.exit_code().is_none() {
                j.mark_stopped("user");
                j.kill();
            }
        }
    }
}

impl Drop for Jobs {
    /// AnyBot ends: so does everything it started (NFR-files-5).
    fn drop(&mut self) {
        for j in &lock(&self.inner).jobs {
            if j.exit_code().is_none() {
                j.kill();
            }
        }
    }
}

/// Ends the command if the tool call is dropped before it was moved to the background.
pub struct Guard {
    pub job: Arc<Job>,
    jobs: Arc<Jobs>,
    armed: bool,
}

impl Guard {
    pub fn new(job: Arc<Job>, jobs: Arc<Jobs>) -> Self {
        Self {
            job,
            jobs,
            armed: true,
        }
    }

    /// The call is over and the command stays (or already ended).
    pub fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        if self.armed {
            self.job.kill();
            self.jobs.stop_terminals(self.job.bot_id);
            self.jobs.remove(&self.job);
        }
    }
}

#[cfg(test)]
#[path = "jobs_tests.rs"]
mod tests;
