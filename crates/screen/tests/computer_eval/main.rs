//! "Does the Bot use the computer as smoothly as a person?" (#514): the SAME `computer` tool the Bot gets, run against the
//! real desktop of this machine through a list of everyday jobs (no model involved). Every step records whether it worked,
//! how long it took, which driver calls (cua-driver: seeing) and which presser (our own wlr or x11 input: pressing) it used,
//! and the screenshot. The report is `target/computer-eval/<time>/report.md`.
//!
//! It moves the real mouse and types on the real keyboard, so it is `#[ignore]`d. Run it by hand, from a terminal of the
//! desktop (WAYLAND_DISPLAY, DISPLAY and XDG_RUNTIME_DIR set), with nobody touching the mouse (tell the user first):
//!
//! `cargo test -p anybot-screen --test computer_eval -- --ignored --nocapture`
//!
//! The driver comes from `target/computer-eval/data/tools` (copied from another data folder's `tools`, or downloaded).
//! It opens a page of its own in Chromium and a document of its own in LibreOffice Writer, and closes them again.

mod harness;
mod scenarios;

#[tokio::test]
#[ignore = "moves the real mouse and keyboard; run by hand from a desktop terminal"]
async fn everyday_jobs_on_the_real_desktop() {
    let mut eval = harness::Eval::start().await;
    scenarios::browser(&mut eval).await;
    scenarios::writer(&mut eval).await;
    eval.finish();
}

#[tokio::test]
#[ignore = "moves the real mouse and keyboard; run by hand from a desktop terminal"]
async fn every_printable_character_reaches_a_browser_field() {
    let mut eval = harness::Eval::start().await;
    scenarios::sweep(&mut eval).await;
    eval.finish();
}
