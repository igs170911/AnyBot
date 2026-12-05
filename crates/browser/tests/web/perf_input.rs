//! How quickly the person's wheel and keys reach a real browser (#545): the time of one input, and how far
//! behind a fast burst leaves the page when the inputs are done one at a time. Manual: prints numbers.
//! `cargo test -p anybot-browser --test web perf_input -- --ignored --nocapture`

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::common::{Call, Site, browser_or_skip, ok};

/// Run `n` inputs one after the other and print the median and the worst time of one.
async fn each(c: &Call, what: &str, inputs: &[Value]) {
    let (b, thread) = (c.browser(), c.setup.thread);
    let mut times = Vec::new();
    for v in inputs {
        let t0 = Instant::now();
        ok(b.input(thread, v).await, what);
        times.push(t0.elapsed().as_micros());
    }
    times.sort_unstable();
    eprintln!(
        "PERF {what}: one input median {:.1} ms, worst {:.1} ms",
        times[times.len() / 2] as f64 / 1000.0,
        times[times.len() - 1] as f64 / 1000.0
    );
}

async fn number(c: &Call, expr: &str) -> f64 {
    let v = ok(c.page().await.evaluate(expr).await, "evaluate");
    v.as_f64().unwrap_or(0.0)
}

/// A burst like a touchpad's (one wheel every `gap`), sent as they come and done in order behind it.
async fn burst(c: &Call, inputs: Vec<Value>, gap: Duration) -> Duration {
    let (b, thread) = (c.browser().clone(), c.setup.thread);
    let (tx, mut rx) = tokio::sync::mpsc::channel::<Value>(64);
    let worker = tokio::spawn(async move {
        while let Some(v) = rx.recv().await {
            let _ = b.input(thread, &v).await;
        }
    });
    for v in inputs {
        let _ = tx.send(v).await;
        tokio::time::sleep(gap).await;
    }
    let sent = Instant::now();
    drop(tx);
    let _ = worker.await;
    sent.elapsed()
}

// FR-br-14
#[tokio::test]
#[ignore = "a measurement for people: cargo test -p anybot-browser --test web perf_input -- --ignored --nocapture"]
async fn perf_input_wheel_and_keys() {
    let Some(exe) = browser_or_skip("perf_input") else {
        return;
    };
    let c = Call::new("perf_input", exe).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": site.url("long.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let wheel = |dy: f64| json!({"type": "wheel", "x": 300.0, "y": 300.0, "dx": 0.0, "dy": dy});
    each(&c, "wheel", &vec![wheel(40.0); 20]).await;
    let moves: Vec<Value> = (0..20)
        .map(|i| json!({"type": "move", "x": 100.0 + f64::from(i), "y": 200.0, "buttons": 0}))
        .collect();
    each(&c, "move", &moves).await;
    ok(c.page().await.evaluate("scrollTo(0, 0)").await, "top");
    let lag = burst(&c, vec![wheel(8.0); 120], Duration::from_millis(8)).await;
    let at = number(&c, "scrollY").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let later = number(&c, "scrollY").await;
    eprintln!(
        "PERF wheel burst (120 every 8 ms): done {} ms after the last one, scrollY {at} then {later}",
        lag.as_millis()
    );
    typing(&c, &site).await;
    c.end().await;
}

/// One key at a time, then bursts of keys (alone and behind pointer moves) into the form's text box.
async fn typing(c: &Call, site: &Site) {
    let out = c
        .run(json!({"action": "open", "url": site.url("form.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    ok(
        c.page()
            .await
            .evaluate("document.getElementById('msg').focus()")
            .await,
        "focus",
    );
    let keys: Vec<Value> = "abcdefghijklmnopqrstuvwxyz0123456789"
        .chars()
        .map(|ch| json!({"type": "key", "key": ch.to_string(), "mods": []}))
        .collect();
    each(c, "key", &keys).await;
    each(c, "text", &vec![json!({"type": "text", "text": "x"}); 20]).await;
    ok(
        c.page()
            .await
            .evaluate("document.getElementById('msg').value = ''")
            .await,
        "clear",
    );
    let lag = burst(c, keys.clone(), Duration::from_millis(10)).await;
    let typed = ok(
        c.page()
            .await
            .evaluate("document.getElementById('msg').value.length")
            .await,
        "len",
    );
    eprintln!(
        "PERF typing burst (36 keys every 10 ms): done {} ms after the last one, {typed} typed",
        lag.as_millis()
    );
    ok(
        c.page()
            .await
            .evaluate("document.getElementById('msg').value = ''")
            .await,
        "clear",
    );
    let mixed: Vec<Value> = keys
        .iter()
        .flat_map(|k| {
            [
                json!({"type": "move", "x": 300.0, "y": 300.0, "buttons": 0}),
                k.clone(),
            ]
        })
        .collect();
    let lag = burst(c, mixed, Duration::from_millis(10)).await;
    let typed = ok(
        c.page()
            .await
            .evaluate("document.getElementById('msg').value.length")
            .await,
        "len",
    );
    eprintln!(
        "PERF typing while the pointer moves (a move before each key, every 10 ms): done {} ms after the last one, {typed} typed",
        lag.as_millis()
    );
}
