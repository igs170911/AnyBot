//! The file manager, the right-click menu, window switching, the open dialog, and "save changes?".

use std::path::PathBuf;

use anybot_tools::ToolOutput;
use serde_json::json;

use crate::harness::{Eval, id_of};
use crate::office::{any, blank_text, dismiss_noise, open, pause, quit};

fn exists(path: PathBuf) -> impl Fn(&ToolOutput) -> Result<(), String> {
    move |_| {
        if path.exists() {
            Ok(())
        } else {
            Err(format!("{} is not there", path.display()))
        }
    }
}

/// Check on disk a moment after the step (the step itself only knows what it saw).
async fn expect_path(e: &mut Eval, what: &str, path: PathBuf) {
    pause(800).await;
    let ok = path.exists() && (!what.contains("file") || path.is_file());
    e.step(
        &format!("check: {what}"),
        json!({"action":"screenshot"}),
        exists(path.clone()),
    )
    .await;
    e.mark_last(ok, &format!("{what}: {ok} ({})", path.display()));
}

/// The number of the `n`th (from 0) listed element whose line has `needle`.
fn nth_id(text: &str, needle: &str, n: usize) -> Option<i64> {
    text.lines()
        .filter(|l| l.starts_with('[') && l.contains(needle))
        .nth(n)
        .and_then(|l| l.trim_start_matches('[').split(']').next())
        .and_then(|v| v.parse().ok())
}

/// A folder in the file manager: new folder, rename by the right-click menu, drag a file into it, switch windows.
pub async fn file_manager(e: &mut Eval) {
    let dir = e.dir.join("fm-eval");
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("note.txt"), "a note\n");
    let args = json!({"action":"open_app","app":"nautilus","file":dir.display().to_string()});
    e.step("open the file manager on a folder", args, any).await;
    e.wait_for("wait for the folder", "fm-eval", 30).await;
    new_folder(e, &dir).await;
    rename_by_menu(e, &dir).await;
    drag_into_folder(e, &dir).await;
    switch_windows(e).await;
    e.step(
        "close the window",
        json!({"action":"key","key":"ctrl+w"}),
        any,
    )
    .await;
}

async fn new_folder(e: &mut Eval, dir: &std::path::Path) {
    e.step(
        "new folder",
        json!({"action":"key","key":"ctrl+shift+n"}),
        any,
    )
    .await;
    pause(800).await;
    e.step("name it", json!({"action":"type","text":"box"}), any)
        .await;
    e.step("confirm", json!({"action":"key","key":"Return"}), any)
        .await;
    expect_path(e, "the folder box exists", dir.join("box")).await;
}

async fn rename_by_menu(e: &mut Eval, dir: &std::path::Path) {
    e.step("look at the files", json!({"action":"screenshot"}), any)
        .await;
    e.click_text("right-click the file", "note.txt", true).await;
    pause(600).await;
    e.step("look at the menu", json!({"action":"screenshot"}), any)
        .await;
    if !e.last.contains("menu item") {
        // the screen said the click did nothing: the first click only gave the window the focus; a person clicks again
        e.click_text("right-click again", "note.txt", true).await;
        pause(600).await;
        e.step(
            "look at the menu again",
            json!({"action":"screenshot"}),
            any,
        )
        .await;
    }
    // the menu entries have no names in the accessibility tree: Rename is the seventh, as the picture shows
    let nth = nth_id(&e.last, "menu item", 6);
    let args = nth.map_or(
        json!({"action":"key","key":"F2"}),
        |id| json!({"action":"click","id":id}),
    );
    e.step("choose Rename (7th entry)", args, any).await;
    pause(600).await;
    e.step(
        "select the old name",
        json!({"action":"key","key":"ctrl+a"}),
        any,
    )
    .await;
    e.step(
        "the new name",
        json!({"action":"type","text":"notes.txt"}),
        any,
    )
    .await;
    e.step(
        "confirm the rename",
        json!({"action":"key","key":"Return"}),
        any,
    )
    .await;
    expect_path(e, "the file was renamed", dir.join("notes.txt")).await;
}

async fn drag_into_folder(e: &mut Eval, dir: &std::path::Path) {
    let out = e
        .step(
            "look at the files again",
            json!({"action":"screenshot"}),
            any,
        )
        .await;
    let (from, to) = (id_of(&out.text, "notes.txt"), id_of(&out.text, "box"));
    let args = match (from, to) {
        (Some(a), Some(b)) => json!({"action":"drag","id":a,"to_id":b}),
        _ => json!({"action":"drag","name":"notes.txt","to_name":"box"}),
    };
    e.step("drag the file onto the folder", args, any).await;
    expect_path(
        e,
        "the file is inside the folder",
        dir.join("box/notes.txt"),
    )
    .await;
}

/// The address of the window that has the focus (Hyprland), to tell two windows of one program apart.
fn active_window() -> String {
    let out = super::harness::hyprctl()
        .args(["-j", "activewindow"])
        .output()
        .map(|o| o.stdout)
        .unwrap_or_default();
    let v: serde_json::Value = serde_json::from_slice(&out).unwrap_or_default();
    v["address"].as_str().unwrap_or("").to_owned()
}

/// Alt+Tab to another window and back; the program in front must change and come back.
async fn switch_windows(e: &mut Eval) {
    e.step(
        "a second window",
        json!({"action":"key","key":"ctrl+n"}),
        any,
    )
    .await;
    pause(1200).await;
    let first = e
        .step(
            "which window is in front",
            json!({"action":"screenshot"}),
            any,
        )
        .await;
    let program = |t: &str| {
        t.lines()
            .find(|l| l.starts_with("最前面的程式："))
            .unwrap_or("")
            .to_owned()
    };
    let before = program(&first.text);
    let window_before = active_window();
    e.step("alt+tab", json!({"action":"key","key":"alt+Tab"}), any)
        .await;
    pause(800).await;
    let after = e
        .step("look after alt+tab", json!({"action":"screenshot"}), any)
        .await;
    // two windows of one program (a file manager's second window) have the same program name: the compositor says which window has the focus
    let moved = program(&after.text) != before || active_window() != window_before;
    e.mark_last(moved, &format!("the window in front changed: {moved}"));
    e.step(
        "close this window",
        json!({"action":"key","key":"ctrl+w"}),
        any,
    )
    .await;
    pause(800).await;
}

/// Ctrl+O in Writer to a file in a folder, then close with unsaved typing and answer "Don’t Save".
pub async fn open_dialog_and_save_prompt(e: &mut Eval) {
    let dir = e.dir.join("fm-eval");
    let _ = std::fs::create_dir_all(&dir);
    let first = e.dir.join("first.fodt");
    let second = dir.join("second.fodt");
    let _ = std::fs::write(&first, blank_text());
    let _ = std::fs::write(&second, blank_text());
    open(e, "soffice", &first, "LibreOffice Writer").await;
    e.step(
        "the open dialog",
        json!({"action":"key","key":"ctrl+o"}),
        any,
    )
    .await;
    e.wait_for("wait for the dialog", "File Chooser|「Open」", 15)
        .await;
    e.step(
        "type the path",
        json!({"action":"type","text":second.display().to_string()}),
        any,
    )
    .await;
    e.step("open it", json!({"action":"key","key":"Return"}), any)
        .await;
    pause(1500).await;
    dismiss_noise(e).await;
    let out = e
        .wait_for("wait for the second document", "second.fodt", 20)
        .await;
    let ok = out.text.contains("second.fodt");
    e.mark_last(ok, &format!("the file was opened through the dialog: {ok}"));
    e.step(
        "type something",
        json!({"action":"type","text":"unsaved words"}),
        any,
    )
    .await;
    e.step(
        "close the document",
        json!({"action":"key","key":"ctrl+w"}),
        any,
    )
    .await;
    let ask = e
        .wait_for("wait for the question", "Don’t Save|Save Document?", 10)
        .await;
    let ok = ask.text.contains("Don’t Save") || ask.text.contains("Save Document?");
    e.mark_last(ok, &format!("the save question was seen: {ok}"));
    if ask.text.contains("Don’t Save") {
        e.click_text("answer Don’t Save", "Don’t Save", false).await;
    } else {
        // this desktop's dialog has no element list: a person presses the underlined letter of the button
        e.step(
            "answer Don’t Save (its underlined letter)",
            json!({"action":"key","key":"alt+n"}),
            any,
        )
        .await;
    }
    pause(1000).await;
    let kept = std::fs::read_to_string(&second).unwrap_or_default();
    e.step("look after", json!({"action":"screenshot"}), any)
        .await;
    e.mark_last(
        !kept.contains("unsaved words"),
        "the file was left as it was",
    );
    quit(e).await;
}
