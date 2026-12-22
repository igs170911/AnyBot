//! The person's input in the live views on its way to be done: what piled up is merged first (the wheel added up,
//! only the newest pointer move, typed text joined), and on a hand each view's is done in the order it came.

use std::collections::HashMap;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::task::JoinSet;

use crate::live::{LiveBrowser, LiveScreen, Looks};

/// The longest one input may take on a hand: after it the next ones go on.
const INPUT_MAX: Duration = Duration::from_secs(10);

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
pub fn merge(inputs: Vec<Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::with_capacity(inputs.len());
    for v in inputs {
        match out.last_mut() {
            Some(last) if folds(last, &v) => fold(last, v),
            _ => out.push(v),
        }
    }
    out
}

/// What the person does in the live views, each view's in the order it came: a release is never done before its press.
#[derive(Default)]
pub(crate) struct Inputs {
    to: HashMap<Option<i64>, mpsc::UnboundedSender<Value>>,
}

impl Inputs {
    /// Do `input` on the screen, or in the tab of `thread`, after the ones given before it.
    pub fn give(
        &mut self,
        input: Value,
        thread: Option<i64>,
        (screen, tab): (&Looks<dyn LiveScreen>, &Looks<dyn LiveBrowser>),
        running: &mut JoinSet<()>,
    ) {
        let to = self.to.entry(thread).or_insert_with(|| {
            let (tx, mut rx) = mpsc::unbounded_channel::<Value>();
            let (screen, tab) = (screen.clone(), tab.clone());
            running.spawn(async move {
                while let Some(first) = rx.recv().await {
                    let mut all = vec![first];
                    while let Ok(v) = rx.try_recv() {
                        all.push(v);
                    }
                    for input in merge(all) {
                        let done = async {
                            match (thread, &screen, &tab) {
                                (None, Some(screen), _) => screen.input(input).await,
                                (Some(t), _, Some(tab)) => tab.input(t, input).await,
                                _ => Ok(()),
                            }
                        };
                        // the host has answered the page already: an input that fails here is only not done
                        let _ = tokio::time::timeout(INPUT_MAX, done).await;
                    }
                }
            });
            tx
        });
        let _ = to.send(input);
    }
}

#[cfg(test)]
mod tests {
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
}
