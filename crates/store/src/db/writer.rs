//! The single writer thread and the pool of read-only connections.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc;

use rusqlite::{Connection, OpenFlags};

use crate::error::{Error, Result};

type Job = Box<dyn FnOnce(&mut Connection) + Send>;

/// Owner of the only write connection. Dropping it waits until the thread has finished the work
/// already sent and closed the connection: a database file is never still open by an old writer
/// once its `Db` is gone (a restore swaps the file and its log right after).
#[derive(Debug)]
pub(crate) struct Writer {
    tx: Option<mpsc::Sender<Job>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take()
            // the last `Db` can go away inside a job, on the writer thread itself
            && t.thread().id() != std::thread::current().id()
        {
            let _ = t.join();
        }
    }
}

impl Writer {
    pub(crate) fn start(mut conn: Connection) -> Result<Self> {
        let (tx, rx) = mpsc::channel::<Job>();
        let thread = std::thread::Builder::new()
            .name("anybot-db-writer".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    job(&mut conn);
                }
            })
            .map_err(|e| Error::io("writer thread", e))?;
        Ok(Self {
            tx: Some(tx),
            thread: Some(thread),
        })
    }

    pub(crate) async fn run<T, F>(&self, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    {
        let (done, wait) = tokio::sync::oneshot::channel();
        let job: Job = Box::new(move |conn| {
            // The caller may have gone away; the write is still committed.
            let _ = done.send(f(conn));
        });
        let tx = self.tx.as_ref().ok_or(Error::WriterGone)?;
        tx.send(job).map_err(|_| Error::WriterGone)?;
        wait.await.map_err(|_| Error::WriterGone)?
    }
}

/// A few read-only connections, handed out one at a time.
#[derive(Debug)]
pub(crate) struct Readers {
    path: PathBuf,
    idle: Mutex<Vec<Connection>>,
}

const MAX_IDLE: usize = 4;

/// The most of the file a reader maps into memory (the most SQLite takes); what is past it is
/// read as usual.
const MAPPED: i64 = 0x7fff_0000;

impl Readers {
    pub(crate) fn new(path: PathBuf) -> Self {
        Self {
            path,
            idle: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn with<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let pooled = self.idle.lock().map_or(None, |mut v| v.pop());
        let conn = match pooled {
            Some(c) => c,
            None => self.open()?,
        };
        let out = f(&conn);
        if let Ok(mut v) = self.idle.lock()
            && v.len() < MAX_IDLE
        {
            v.push(conn);
        }
        out
    }

    fn open(&self) -> Result<Connection> {
        let conn = Connection::open_with_flags(
            &self.path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        // Pages are read where the system already keeps the file in memory. Copied in one by one
        // (the default), each reader keeps 2 MB of them and drops them all at every write, and
        // several readers at once spend their time waiting for each other.
        conn.pragma_update(None, "mmap_size", MAPPED)?;
        crate::pack::register(&conn)?;
        Ok(conn)
    }
}

#[cfg(test)]
#[path = "writer_tests.rs"]
mod tests;
