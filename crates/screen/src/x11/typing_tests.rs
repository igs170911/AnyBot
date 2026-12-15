//! The typing of a Chinese text into a Writer that has just started, on this desktop (run by hand under the desktop lock:
//! `flock target/real-desktop.lock cargo test -p anybot-screen --lib real_desktop_typing -- --ignored --nocapture`).
//!
//! Measured on this machine (GNOME 46 on X11, ibus running, LibreOffice 24.2), 20 new Writers, a four-character Chinese heading typed 1.5 s after
//! the window shows: before the change (one spare key rebound for each character) 20 of 20 texts were wrong, 40 of 80
//! characters lost; with all the keys bound first (this file's subject) 0 of 20. A text box of GTK 3 never lost one either way.

use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use super::*;
use crate::keys::keysym_of_char;

/// An empty text document (flat OpenDocument), so every run starts from the same file.
const EMPTY_FODT: &str = r#"<?xml version="1.0" encoding="UTF-8"?><office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:version="1.3" office:mimetype="application/vnd.oasis.opendocument.text"><office:body><office:text><text:p/></office:text></office:body></office:document>"#;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// A new Writer for every text, typed into `settle_ms` after its window shows, the way the evaluation does.
fn writer_fresh(x: &X11, settle_ms: u64) -> (u32, usize, Vec<String>) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/typing-real-lo");
    let file = dir.join("typing-real.fodt");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&file, EMPTY_FODT).unwrap();
    let profile = format!(
        "-env:UserInstallation=file://{}/profile",
        dir.canonicalize().unwrap().display()
    );
    let geo = |args: &[&str]| Command::new("xdotool").args(args).output().unwrap();
    let text = "\u{8a55}\u{6e2c}\u{6a19}\u{984c}";
    let (mut bad, mut lost, n) = (0u32, 0usize, 20);
    let mut seen = Vec::new();
    for _ in 0..n {
        let mut child = Command::new("soffice")
            .arg(&profile)
            .arg("--writer")
            .arg("--norestore")
            .arg(&file)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut id = String::new();
        for _ in 0..120 {
            sleep(ms(500));
            let found = String::from_utf8(
                geo(&["search", "--onlyvisible", "--name", "typing-real.fodt"]).stdout,
            )
            .unwrap();
            if let Some(w) = found.lines().last() {
                id = w.trim().to_owned();
                break;
            }
        }
        geo(&["windowmove", &id, "100", "100"]);
        geo(&["windowsize", &id, "900", "600"]);
        sleep(ms(settle_ms));
        x.key(0, 0xff1b).unwrap();
        x.click((500, 400), Button::Left, 1, 0).unwrap();
        sleep(ms(300));
        x.type_text(text).unwrap();
        sleep(ms(600));
        x.key(CTRL, keysym_of_char('a')).unwrap();
        sleep(ms(300));
        let out = Command::new("xsel").args(["-p", "-o"]).output().unwrap();
        let got = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if got != text {
            bad += 1;
            lost += text.chars().count().saturating_sub(got.chars().count());
            seen.push(got);
        }
        x.key(CTRL, keysym_of_char('q')).unwrap();
        sleep(ms(1500));
        for w in String::from_utf8(geo(&["search", "--name", "Save Document"]).stdout)
            .unwrap()
            .lines()
        {
            geo(&["windowfocus", w]);
            sleep(ms(800));
            x.key(ALT, keysym_of_char('n')).unwrap();
        }
        sleep(ms(1500));
        let _ = child.wait();
    }
    (bad, lost, seen)
}

#[test]
#[ignore = "types on the real keyboard"]
fn real_desktop_typing_chinese_into_a_new_writer_loses_no_character() {
    let x = probe().unwrap();
    let (bad, lost, seen) = writer_fresh(&x, 1500);
    eprintln!("RESULT fresh Writer: {bad}/20 texts wrong, {lost} characters lost, e.g. {seen:?}");
    assert_eq!(bad, 0, "texts that lost characters: {seen:?}");
}
