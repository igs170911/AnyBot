//! How smooth the live view is, measured on a real browser: pictures per second on a busy page, and the
//! time from the person's input to the next picture. Manual: they print numbers and assert nothing hard.
//! `cargo test -p anybot-browser --test web perf -- --ignored --nocapture`

use std::time::{Duration, Instant};

use serde_json::json;
use tokio::sync::mpsc;

use super::common::{Call, Site, browser_or_skip, click};

async fn frames_for(
    rx: &mut mpsc::Receiver<(&'static str, serde_json::Value)>,
    span: Duration,
) -> usize {
    let end = Instant::now() + span;
    let mut n = 0;
    while let Ok(Some((name, _))) = tokio::time::timeout_at(end.into(), rx.recv()).await {
        if name == "frame" {
            n += 1;
        }
    }
    n
}

// FR-br-13
#[tokio::test]
#[ignore = "a measurement for people: cargo test -p anybot-browser --test web perf -- --ignored --nocapture"]
async fn perf_frames_per_second_and_input_to_picture() {
    let Some(exe) = browser_or_skip("perf") else {
        return;
    };
    let c = Call::new("perf", exe).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": site.url("perf-busy.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let (tx, mut rx) = mpsc::channel(4);
    let browser = c.browser().clone();
    let thread = c.setup.thread;
    let follow = tokio::spawn(async move { browser.follow(thread, tx).await });
    tokio::time::sleep(Duration::from_secs(1)).await;
    let n = frames_for(&mut rx, Duration::from_secs(5)).await;
    eprintln!("PERF busy page: {:.1} pictures per second", n as f64 / 5.0);
    let out = c
        .run(json!({"action": "open", "url": site.url("perf-quiet.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    tokio::time::sleep(Duration::from_secs(1)).await;
    while rx.try_recv().is_ok() {}
    let page = c.page().await;
    let at = json!({"x": 300.0, "y": 200.0});
    let mut times = Vec::new();
    for _ in 0..15 {
        while rx.try_recv().is_ok() {}
        let t0 = Instant::now();
        click(&page, &at).await;
        loop {
            match tokio::time::timeout(Duration::from_secs(3), rx.recv()).await {
                Ok(Some(("frame", _))) => break,
                Ok(Some(_)) => {}
                _ => break,
            }
        }
        times.push(t0.elapsed().as_millis());
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    times.sort_unstable();
    eprintln!(
        "PERF input to picture (quiet page): median {} ms, worst {} ms, all {times:?}",
        times[times.len() / 2],
        times[times.len() - 1]
    );
    follow.abort();
    c.end().await;
}

// FR-br-13
#[tokio::test]
#[ignore = "a measurement for people: cargo test -p anybot-browser --test web perf -- --ignored --nocapture"]
async fn perf_what_the_page_can_tell_about_automation() {
    let Some(exe) = browser_or_skip("perf_auto") else {
        return;
    };
    let c = Call::new("perf_auto", exe).await;
    let site = Site::start().await;
    let out = c
        .run(json!({"action": "open", "url": site.url("index.html")}))
        .await;
    assert!(!out.is_error, "{}", out.text);
    let page = c.page().await;
    let v = page
        .evaluate("JSON.stringify({webdriver: navigator.webdriver, ua: navigator.userAgent, plugins: navigator.plugins.length, langs: navigator.languages})")
        .await;
    eprintln!("PERF page sees: {v:?}");
    c.end().await;
}

// FR-br-13
#[tokio::test]
#[ignore = "opens a real site (apple.com, read only): cargo test -p anybot-browser --test web perf_real -- --ignored --nocapture"]
async fn perf_real_site_pictures_per_second_and_wheel_to_picture() {
    let Some(exe) = browser_or_skip("perf_real") else {
        return;
    };
    let c = Call::new("perf_real", exe).await;
    let out = c
        .run(json!({"action": "open", "url": "https://www.apple.com/tw/"}))
        .await;
    eprintln!("PERF real open: {}", out.text.lines().next().unwrap_or(""));
    let (tx, mut rx) = mpsc::channel(4);
    let browser = c.browser().clone();
    let thread = c.setup.thread;
    let follow = tokio::spawn(async move { browser.follow(thread, tx).await });
    tokio::time::sleep(Duration::from_secs(3)).await;
    let n = frames_for(&mut rx, Duration::from_secs(5)).await;
    eprintln!(
        "PERF real site while idle: {:.1} pictures per second",
        n as f64 / 5.0
    );
    let page = c.page().await;
    let mut times = Vec::new();
    for i in 0..12 {
        while rx.try_recv().is_ok() {}
        let wheel = json!({"type": "wheel", "x": 600.0, "y": 400.0, "dx": 0.0, "dy": if i % 2 == 0 { 300.0 } else { -300.0 }});
        let t0 = Instant::now();
        let _ = anybot_browser::send_input(&page, &wheel).await;
        loop {
            match tokio::time::timeout(Duration::from_secs(3), rx.recv()).await {
                Ok(Some(("frame", _))) => break,
                Ok(Some(_)) => {}
                _ => break,
            }
        }
        times.push(t0.elapsed().as_millis());
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    times.sort_unstable();
    eprintln!(
        "PERF real site wheel to picture: median {} ms, worst {} ms, all {times:?}",
        times[times.len() / 2],
        times[times.len() - 1]
    );
    let scrolling = frames_for(&mut rx, Duration::from_millis(1)).await;
    let _ = scrolling;
    follow.abort();
    c.end().await;
}
