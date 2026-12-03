//! The task that runs a thread: one turn after another while messages wait.

use std::sync::Arc;

use anybot_store::Thread;

use crate::agent::{Active, Agent};
use crate::group;

/// Ends the runner's registration even if the task panics.
struct Registration {
    agent: Agent,
    thread_id: i64,
    active: Arc<Active>,
}

impl Drop for Registration {
    fn drop(&mut self) {
        self.agent.deactivate(self.thread_id, &self.active);
    }
}

/// Run turns until no message is waiting.
pub(crate) async fn run_thread(agent: Agent, thread: Thread, active: Arc<Active>) {
    let _registration = Registration {
        agent: agent.clone(),
        thread_id: thread.id,
        active: active.clone(),
    };
    loop {
        if let Err(e) = group::run(&agent, &thread, &active).await {
            eprintln!("thread error: {e}");
        }
        agent.start_title(&thread);
        agent.inner.curator.turn_ended(thread.bot_id, thread.id);
        let l = agent.lock_of(thread.id);
        let _g = l.lock().await;
        let first = Agent::take_first(&active);
        let next = match agent.drain_queue(&thread, &first).await {
            // a background command that ended meanwhile gets a turn too (#292)
            Ok(0) if !*active.stop.borrow() => {
                agent.note_ended_jobs(&thread).await.map(usize::from)
            }
            other => other,
        };
        match next {
            Ok(n) if n > 0 => {
                active.stop.send_replace(false);
            }
            other => {
                if let Err(e) = other {
                    eprintln!("thread error: {e}");
                }
                // Still under the thread's lock: a message sent from now on
                // starts a new runner instead of queueing behind this one.
                agent.deactivate(thread.id, &active);
                return;
            }
        }
    }
}
