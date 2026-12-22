//! The person's input on its way to a live view (#545): never a queue the page has to wait behind. What
//! piled up while the last input was being done is merged first (the wheel added up, only the newest
//! pointer move, typed text joined), and an input that does not finish in time is given up on and told.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use anybot_machine::merge;
use serde_json::{Value, json};
use tokio::sync::{Notify, mpsc};

use super::Down;

/// How many inputs may wait; more than that (only when the page stopped answering for a while) are dropped.
pub(super) const WAITING: usize = 1024;
/// The longest one input may take: after it the next ones go on and the person is told.
pub(super) const INPUT_MAX: Duration = Duration::from_secs(10);

/// What became of one input: `Err` holds the code the page translates.
pub(crate) type Done = Result<(), String>;

/// What the page is told when an input did not go through: `{"notice": "input_failed", "code": …}`.
fn failed(code: &str) -> Down {
    Down::State(json!({ "notice": "input_failed", "code": code }))
}

/// Hand what the person sent to `work`, merged as it piles up, and ask the pump to look when each is done.
/// A failure (or an input that takes longer than `max`) is told down `tell`, and the next goes on.
pub(super) fn take_input<W, F>(
    work: W,
    poke: Arc<Notify>,
    tell: mpsc::WeakSender<Down>,
    max: Duration,
) -> (mpsc::Sender<Value>, tokio::task::JoinHandle<()>)
where
    W: Fn(Value) -> F + Send + 'static,
    F: Future<Output = Done> + Send + 'static,
{
    let (tx, mut rx) = mpsc::channel::<Value>(WAITING);
    let task = tokio::spawn(async move {
        while let Some(first) = rx.recv().await {
            let mut all = vec![first];
            while let Ok(v) = rx.try_recv() {
                all.push(v);
            }
            for v in merge(all) {
                let code = match tokio::time::timeout(max, work(v)).await {
                    Ok(Ok(())) => None,
                    Ok(Err(code)) => Some(code),
                    Err(_) => Some("input_timeout".to_owned()),
                };
                if let Some(code) = code {
                    eprintln!("live input failed: {code}");
                    if let Some(tell) = tell.upgrade() {
                        let _ = tell.send(failed(&code)).await;
                    }
                }
                poke.notify_one();
            }
        }
    });
    (tx, task)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    fn wheel(dy: f64) -> Value {
        json!({"type": "wheel", "x": 1.0, "y": 2.0, "dx": 0.0, "dy": dy})
    }

    // FR-br-14
    #[tokio::test]
    async fn inputs_sent_while_one_is_being_done_are_done_merged_after_it() {
        let done = Arc::new(Mutex::new(Vec::new()));
        let poke = Arc::new(Notify::new());
        let (gate_tx, gate_rx) = tokio::sync::oneshot::channel::<()>();
        let gate = Arc::new(tokio::sync::Mutex::new(Some(gate_rx)));
        let seen = done.clone();
        let (down, _rx) = mpsc::channel(4);
        let (tx, task) = take_input(
            move |v| {
                let (seen, gate) = (seen.clone(), gate.clone());
                async move {
                    // the first input is slow: the rest pile up behind it
                    if let Some(rx) = gate.lock().await.take() {
                        let _ = rx.await;
                    }
                    seen.lock().unwrap().push(v);
                    Ok(())
                }
            },
            poke.clone(),
            down.downgrade(),
            INPUT_MAX,
        );
        tx.send(json!({"type": "key", "key": "a"})).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        for _ in 0..50 {
            tx.send(wheel(2.0)).await.unwrap();
        }
        gate_tx.send(()).unwrap();
        drop(tx);
        task.await.unwrap();
        let done = done.lock().unwrap();
        assert_eq!(done.len(), 2, "{done:?}");
        assert_eq!(done[1]["dy"].as_f64(), Some(100.0));
    }

    // FR-br-14
    #[tokio::test]
    async fn an_input_that_fails_or_hangs_is_told_and_the_next_goes_on() {
        let done = Arc::new(Mutex::new(Vec::new()));
        let seen = done.clone();
        let (down, mut told) = mpsc::channel(4);
        let (tx, task) = take_input(
            move |v| {
                let seen = seen.clone();
                async move {
                    match v["type"].as_str() {
                        Some("down") => std::future::pending::<Done>().await,
                        Some("up") => Err("browser_input".to_owned()),
                        _ => {
                            seen.lock().unwrap().push(v);
                            Ok(())
                        }
                    }
                }
            },
            Arc::new(Notify::new()),
            down.downgrade(),
            Duration::from_millis(100),
        );
        for t in ["down", "up", "key"] {
            tx.send(json!({"type": t})).await.unwrap();
        }
        let first = told.recv().await.unwrap();
        assert_eq!(first, failed("input_timeout"));
        let second = told.recv().await.unwrap();
        assert_eq!(
            second,
            Down::State(json!({"notice": "input_failed", "code": "browser_input"}))
        );
        drop(tx);
        task.await.unwrap();
        assert_eq!(done.lock().unwrap().len(), 1);
    }
}
