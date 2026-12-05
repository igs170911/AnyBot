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
//! Every run also adds a line to `target/computer-eval/scoreboard.jsonl` and writes `scoreboard.md` again, to compare runs (M4-29).
//!
//! It opens a page of its own in Chromium and a document of its own in LibreOffice Writer, and closes them again.

mod browser;
mod desk;
mod files;
mod harness;
mod office;
mod scoreboard;
mod shop;
mod signup;

#[tokio::test]
#[ignore = "moves the real mouse and keyboard; run by hand from a desktop terminal"]
async fn everyday_jobs_on_the_real_desktop() {
    let mut eval = harness::Eval::start("x").await;
    browser::browse_and_copy(&mut eval).await;
    browser::close_tab(&mut eval).await;
    browser::own_page_is_refused(&mut eval).await;
    eval.finish();
}

#[tokio::test]
#[ignore = "moves the real mouse and keyboard; run by hand from a desktop terminal"]
async fn every_printable_character_reaches_a_browser_field() {
    let mut eval = harness::Eval::start("x").await;
    browser::sweep(&mut eval).await;
    eval.finish();
}

#[tokio::test]
#[ignore = "moves the real mouse and keyboard; run by hand from a desktop terminal"]
async fn the_wheel_scrolls_a_page() {
    let mut eval = harness::Eval::start("wheel").await;
    browser::wheel(&mut eval).await;
    eval.finish();
}

#[tokio::test]
#[ignore = "moves the real mouse and keyboard; run by hand from a desktop terminal"]
async fn what_the_browser_copied_is_pasted_into_a_document() {
    let mut eval = harness::Eval::start("copy-paste").await;
    browser::browse_and_copy(&mut eval).await;
    let copied = browser::clipboard();
    office::paste_and_save(&mut eval, &copied).await;
    browser::close_tab(&mut eval).await;
    eval.finish();
}

#[tokio::test]
#[ignore = "moves the real mouse and keyboard; run by hand from a desktop terminal"]
async fn a_heading_in_bold_and_a_table_are_saved_as_docx() {
    let mut eval = harness::Eval::start("writer-docx").await;
    office::writer(&mut eval).await;
    eval.finish();
}

#[tokio::test]
#[ignore = "moves the real mouse and keyboard; run by hand from a desktop terminal"]
async fn a_sum_is_worked_out_in_calc() {
    let mut eval = harness::Eval::start("calc-sum").await;
    office::calc(&mut eval).await;
    eval.finish();
}

#[tokio::test]
#[ignore = "moves the real mouse and keyboard; run by hand from a desktop terminal"]
async fn files_are_made_renamed_and_dragged_in_the_file_manager() {
    let mut eval = harness::Eval::start("file-manager").await;
    files::file_manager(&mut eval).await;
    eval.finish();
}

#[tokio::test]
#[ignore = "moves the real mouse and keyboard; run by hand from a desktop terminal"]
async fn a_file_is_opened_through_the_dialog_and_the_save_question_is_answered() {
    let mut eval = harness::Eval::start("open-dialog").await;
    files::open_dialog_and_save_prompt(&mut eval).await;
    eval.finish();
}

#[tokio::test]
#[ignore = "moves the real mouse and keyboard; run by hand from a desktop terminal"]
async fn a_sign_up_form_is_filled_in_one_batch_and_the_code_is_handed_over() {
    let mut eval = harness::Eval::start("signup").await;
    signup::sign_up(&mut eval).await;
    eval.finish();
}

#[tokio::test]
#[ignore = "moves the real mouse and keyboard; run by hand from a desktop terminal"]
async fn the_persons_own_browser_is_used_signed_in_and_the_payment_is_handed_over() {
    let mut eval = harness::Eval::start("shop").await;
    shop::buy_signed_in(&mut eval).await;
    eval.finish();
}
