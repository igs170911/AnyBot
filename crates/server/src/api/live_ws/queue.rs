//! The person's input on its way to a live view (#545): never a queue the page has to wait behind. What
//! piled up while the last input was being done is merged first (the wheel added up, only the newest
//! pointer move, typed text joined), and an input that does not finish in time is given up on and told.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::{Notify, mpsc};

use super::Down;

/// How many inputs may wait; more than that (only when the page stopped answering for a while) are dropped.
pub(super) const WAITING: usize = 1024;
/// The longest one input may take: after it the next ones go on and the person is told.
pub(super) const INPUT_MAX: Duration = Duration::from_secs(10);

/// What became of one input: `Err` holds the code the page translates.
pub(crate) type Done = Result<(), String>;

fn kind(v: &Value) -> &str {
    v["type"].as_str().unwrap_or_default()
}

/// Whether `next` can be folded into `last`: the same kind, at the same keys held, for the wheel (by notches or
/// by pixels), pointer moves, text and what is still held.
fn folds(last: &Value, next: &Value) -> bool {
    match (kind(last), kind(next)) {
        ("wheel", "wheel") => last["mods"] == next["mods"] && last["fine"] == next["fine"],
        ("move", "move") => last["buttons"] == next["buttons"],
        ("text", "text") | ("held", "held") => true,
        _ => false,
    }
}

/// Fold `next` into `last`: the wheel adds up where the pointer is now, a move and what is held are only the newest, text joins.
fn fold(last: &mut Value, next: Value) {
    match kind(&next) {
        "wheel" => {
            let sum = |k: &str| last[k].as_f64().unwrap_or(0.0) + next[k].as_f64().unwrap_or(0.0);
            let (dx, dy) = (sum("dx"), sum("dy"));
            *last = next;
            last["dx"] = json!(dx);
            last["dy"] = json!(dy);
        }
        "text" => {
            let joined = format!(
                "{}{}",
                last["text"].as_str().unwrap_or_default(),
                next["text"].as_str().unwrap_or_default()
            );
            last["text"] = json!(joined);
        }
        _ => *last = next,
    }
}

/// The inputs as they are to be done: neighbours that fold are one, the order is kept.
pub(super) fn merge(inputs: Vec<Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::with_capacity(inputs.len());
    for v in inputs {
        match out.last_mut() {
            Some(last) if folds(last, &v) => fold(last, v),
            _ => out.push(v),
        }
    }
    out
}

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
    #[test]
    fn what_piled_up_is_merged_the_wheel_added_moves_the_newest_text_joined_and_order_kept() {
        let mut last = wheel(30.0);
        last["x"] = json!(9.0);
        let got = merge(vec![
            json!({"type": "move", "x": 1, "y": 1, "buttons": 0}),
            json!({"type": "move", "x": 5, "y": 6, "buttons": 0}),
            wheel(10.0),
            wheel(-4.0),
            last,
            json!({"type": "text", "text": "ab"}),
            json!({"type": "text", "text": "c"}),
            json!({"type": "key", "key": "Enter", "mods": []}),
            json!({"type": "text", "text": "d"}),
            json!({"type": "move", "x": 7, "y": 7, "buttons": 1}),
            json!({"type": "move", "x": 8, "y": 8, "buttons": 0}),
        ]);
        assert_eq!(got.len(), 7, "{got:?}");
        assert_eq!(got[0]["x"], 5);
        assert_eq!(
            (got[1]["dy"].as_f64(), got[1]["x"].as_f64()),
            (Some(36.0), Some(9.0))
        );
        assert_eq!(got[2]["text"], "abc");
        assert_eq!(got[3]["key"], "Enter");
        assert_eq!(got[4]["text"], "d");
        // a drag and a move with nothing held are not the same kind of move
        assert_eq!(
            (got[5]["buttons"].as_i64(), got[6]["buttons"].as_i64()),
            (Some(1), Some(0))
        );
        // notches and pixels are not the same turn, and what is held is only the newest
        let mut fine = wheel(3.0);
        fine["fine"] = json!(true);
        assert_eq!(merge(vec![wheel(100.0), fine.clone(), fine]).len(), 2);
        let held = |codes: Value| json!({"type": "held", "codes": codes});
        let got = merge(vec![held(json!(["Tab", "F5"])), held(json!([]))]);
        assert_eq!(got, [held(json!([]))]);
        // presses never fold
        let presses = vec![json!({"type": "down"}), json!({"type": "down"})];
        assert_eq!(merge(presses).len(), 2);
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
