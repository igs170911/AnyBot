//! Running the calls of one step: the gate decides one call at a time, in
//! order; each call it lets through starts at once and runs beside the others,
//! except that calls naming the same path wait for each other, and so do the
//! calls of a tool that works one shared thing (the screen, the browser page). After a refusal
//! the step's later calls are cancelled, each with a result of its own.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::Poll;

use anybot_provider::Part;
use serde_json::Value;
use tokio::sync::{Mutex, mpsc};

use super::exec::{Admit, Ran, Ready};
use super::machine::{End, Phase};
use super::{Call, Turn};
use crate::error::Result;

type Running<'a> = Pin<Box<dyn Future<Output = (usize, Result<Ran>)> + Send + 'a>>;

/// One lock per path named by a call of the step.
#[derive(Default)]
struct PathLocks(std::sync::Mutex<HashMap<String, Arc<Mutex<()>>>>);

impl PathLocks {
    fn of(&self, path: &str) -> Arc<Mutex<()>> {
        crate::agent::lock(&self.0)
            .entry(path.to_owned())
            .or_default()
            .clone()
    }
}

/// The path a call works on, if its arguments name one.
fn path_of(args: &Value) -> Option<String> {
    let p = args.get("path")?.as_str()?.trim();
    (!p.is_empty()).then(|| p.trim_end_matches('/').to_owned())
}

/// Poll every running call, taking in new ones from `rx`, until `rx` is
/// closed and all have ended.
async fn run_all<'a>(mut rx: mpsc::UnboundedReceiver<Running<'a>>) -> Vec<(usize, Result<Ran>)> {
    let mut running: Vec<Option<Running<'a>>> = Vec::new();
    let mut done = Vec::new();
    let mut open = true;
    std::future::poll_fn(|cx| {
        while open {
            match rx.poll_recv(cx) {
                Poll::Ready(Some(f)) => running.push(Some(f)),
                Poll::Ready(None) => open = false,
                Poll::Pending => break,
            }
        }
        for slot in &mut running {
            if let Some(f) = slot
                && let Poll::Ready(out) = f.as_mut().poll(cx)
            {
                done.push(out);
                *slot = None;
            }
        }
        if !open && running.iter().all(Option::is_none) {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
    done
}

impl Turn<'_> {
    /// Run the step's calls; their results go to the model in the order the
    /// model asked for them.
    pub(super) async fn run_tools(&mut self, calls: Vec<Call>) -> Result<Phase> {
        let me: &Self = self;
        let locks = PathLocks::default();
        let (tx, rx) = mpsc::unbounded_channel::<Running<'_>>();
        let check = async {
            let mut over: Vec<(usize, Result<Ran>)> = Vec::new();
            let mut refused = false;
            for (i, call) in calls.iter().enumerate() {
                if *me.stop.borrow() {
                    break;
                }
                if refused {
                    over.push((i, me.cancelled(call).await));
                    continue;
                }
                match me.admit(call).await {
                    Ok(Admit::Over(ran, denied)) => {
                        refused = denied;
                        let stopped = matches!(ran, Ran::Stopped);
                        over.push((i, Ok(ran)));
                        if stopped {
                            break;
                        }
                    }
                    Ok(Admit::Go(ready)) => {
                        let _ = tx.send(Box::pin(me.run_locked(i, ready, &locks)));
                    }
                    Err(e) => {
                        over.push((i, Err(e)));
                        break;
                    }
                }
            }
            drop(tx);
            over
        };
        let (over, ran) = tokio::join!(check, run_all(rx));
        let mut by_index: Vec<Option<Ran>> = calls.iter().map(|_| None).collect();
        for (i, r) in over.into_iter().chain(ran) {
            if let Some(slot) = by_index.get_mut(i) {
                *slot = Some(r?);
            }
        }
        self.collect(calls, by_index)
    }

    /// Run one call after the earlier calls naming the same path, or of the same one-at-a-time tool (three `type`
    /// calls of one step clicking and typing at once put the words in each other's fields).
    async fn run_locked(&self, i: usize, ready: Ready, locks: &PathLocks) -> (usize, Result<Ran>) {
        let key = if ready.tool.one_at_a_time() {
            Some(format!("\0tool:{}", ready.tool.name()))
        } else {
            path_of(&ready.args)
        };
        let lock = key.map(|p| locks.of(&p));
        let _held = match &lock {
            Some(l) => Some(l.lock().await),
            None => None,
        };
        (i, self.execute(ready).await)
    }

    /// The results in the order asked for; the turn ends if the user stopped it.
    fn collect(&mut self, calls: Vec<Call>, ran: Vec<Option<Ran>>) -> Result<Phase> {
        let mut results = Vec::new();
        let mut pictures = Vec::new();
        let mut stopped = false;
        for (call, ran) in calls.into_iter().zip(ran) {
            match ran {
                Some(Ran::Result(content, is_error, picture)) => {
                    pictures.extend(picture);
                    let error = is_error.then_some(content.as_str());
                    let read = self
                        .tools
                        .iter()
                        .any(|t| t.name() == call.name && t.kind() == Some("read"));
                    self.tracker
                        .record(&call.name, &call.args_json, error, read);
                    results.push(Part::ToolResult {
                        id: call.id,
                        content,
                        is_error,
                    });
                }
                Some(Ran::Stopped) | None => stopped = true,
            }
        }
        if stopped {
            // this step's words are already in the step's own event
            self.step_text.clear();
            return Ok(Phase::End(End::Stopped));
        }
        // the pictures come after every result: the results of one step stay together
        results.extend(pictures);
        Ok(Phase::Review(results))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::path_of;

    #[test]
    fn calls_are_kept_apart_by_the_path_they_name() {
        assert_eq!(
            path_of(&json!({ "path": "a/b.txt" })),
            Some("a/b.txt".into())
        );
        assert_eq!(path_of(&json!({ "path": "dir/" })), Some("dir".into()));
        assert_eq!(path_of(&json!({ "path": " " })), None);
        assert_eq!(path_of(&json!({ "command": "ls" })), None);
    }
}
