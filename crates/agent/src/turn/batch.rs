//! Running the calls of one step: the gate decides one call at a time, in
//! order; each call it lets through starts at once and runs beside the others,
//! unless its footprint (see `footprint.rs`) says it must wait: a call on the
//! same file waits for it, a call whose footprint is unknown runs alone, and a
//! tool that works one shared thing runs its calls in order. After a refusal
//! the step's later calls are cancelled, each with a result of its own.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::Poll;

use anybot_provider::Part;
use tokio::sync::{Mutex, RwLock, mpsc};

use super::exec::{Admit, Ran, Ready};
use super::footprint::{Footprint, Hold, Resource, of};
use super::machine::{End, Phase};
use super::{Call, Turn};
use crate::error::Result;
use crate::looping::Gave;

type Running<'a> = Pin<Box<dyn Future<Output = (usize, Result<Ran>)> + Send + 'a>>;

/// The step's lock (shared by the calls that may run beside each other, taken
/// alone by a call of unknown footprint), and one lock per resource.
#[derive(Default)]
struct Locks {
    step: RwLock<()>,
    resources: std::sync::Mutex<HashMap<Resource, Arc<Mutex<()>>>>,
}

impl Locks {
    fn of(&self, resource: &Resource) -> Arc<Mutex<()>> {
        crate::agent::lock(&self.resources)
            .entry(resource.clone())
            .or_default()
            .clone()
    }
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
        let locks = Locks::default();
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
        me.early_leftover().await?;
        let mut by_index: Vec<Option<Ran>> = calls.iter().map(|_| None).collect();
        for (i, r) in over.into_iter().chain(ran) {
            if let Some(slot) = by_index.get_mut(i) {
                *slot = Some(r?);
            }
        }
        self.collect(calls, by_index)
    }

    /// Run one call once the calls it must wait for are done: the step's lock
    /// as its footprint says, then its resource (three `type` calls of one step
    /// clicking and typing at once put the words in each other's fields).
    async fn run_locked(&self, i: usize, ready: Ready, locks: &Locks) -> (usize, Result<Ran>) {
        let Footprint { hold, resource } = of(&ready);
        let _shared = match hold {
            Hold::Shared => Some(locks.step.read().await),
            Hold::Exclusive => None,
        };
        let _alone = match hold {
            Hold::Exclusive => Some(locks.step.write().await),
            Hold::Shared => None,
        };
        let lock = resource.map(|r| locks.of(&r));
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
                Some(Ran::Result(content, is_error, picture, err_kind)) => {
                    pictures.extend(picture);
                    let gave = Gave {
                        text: &content,
                        failed: is_error,
                        kind: err_kind,
                    };
                    let read = self
                        .tools
                        .iter()
                        .any(|t| t.name() == call.name && t.kind() == Some("read"));
                    self.tracker
                        .record_gave(&call.name, &call.args_json, gave, read);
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
