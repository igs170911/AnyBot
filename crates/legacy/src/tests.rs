//! Unit tests for `legacy`.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::*;
use crate::test_support::{CANARY, Shape, write_old_folder};

fn folder(name: &str, shape: &Shape) -> PathBuf {
    let dir = anybot_store::scratch::dir("legacy-read", name);
    write_old_folder(&dir.join("old"), shape);
    dir
}

fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p.clone());
                out.insert(p, Vec::new());
            } else {
                out.insert(p.clone(), std::fs::read(&p).unwrap());
            }
        }
    }
    out
}

// NFR-mig-4: a folder shaped like the person's real one gives the same counts
#[test]
fn a_usage_like_folder_reads_with_the_right_counts() {
    let dir = folder("usage", &Shape::default());
    let old = read(&dir.join("old"), &FileKeys, &dir.join("work")).unwrap();
    let p = old.preview();
    assert_eq!((p.bots, p.providers, p.keys), (3, 4, 3));
    assert_eq!(p.messages, 26 * 2 + 4 + 2);
    assert_eq!(
        (p.threads, p.skills, p.pages, p.mcp, p.memories),
        (3, 3, 5, 4, 2)
    );
    assert_eq!(p.orphan_pages, 4);
    assert_eq!(p.rules, 2);
    assert_eq!(
        p.permission_switches,
        ["direct_mode", "smart_mode", "auto_review"]
    );
    assert!(
        p.skipped
            .iter()
            .any(|s| s.name == "browser" && s.why == "browser_keys")
    );
    assert!(
        p.skipped
            .iter()
            .any(|s| s.name == "docs.db" && s.why == "cache")
    );
    let master = old.bots.iter().find(|b| b.name == "Master").unwrap();
    assert_eq!(master.instructions, "Be calm.\n\nHelp Dan.");
    assert_eq!(
        master.model,
        ("custom".to_owned(), "qwen3.8-flash-next".to_owned())
    );
    assert_eq!(master.thinking, "deep");
}

// FR-mig-9, NFR-mig-1: every file of the old folder is the same before and after, and nothing is added
#[test]
fn reading_changes_nothing_in_the_old_folder() {
    let dir = folder(
        "same",
        &Shape {
            vault: true,
            ..Shape::default()
        },
    );
    let before = snapshot(&dir.join("old"));
    let old = read(&dir.join("old"), &FileKeys, &dir.join("work")).unwrap();
    assert_eq!(old.vault.len(), 1);
    assert_eq!(snapshot(&dir.join("old")), before);
}

// NFR-mig-2: opened keys never show in the preview or in debug output
#[test]
fn the_canary_key_is_not_in_the_preview_or_debug_text() {
    let dir = folder(
        "canary",
        &Shape {
            vault: true,
            ..Shape::default()
        },
    );
    let old = read(&dir.join("old"), &FileKeys, &dir.join("work")).unwrap();
    let custom = old.providers.iter().find(|p| p.key == "custom").unwrap();
    assert_eq!(custom.api_key.as_ref().unwrap().expose(), CANARY);
    let json = serde_json::to_string(&old.preview()).unwrap();
    assert!(!json.contains(CANARY));
    let debug = format!("{old:?}");
    assert!(
        !debug.contains(CANARY) && !debug.contains("pw-vault") && !debug.contains("mcp-secret-1")
    );
}

// FR-mig-3: without the old key, the keys are listed to be typed again
#[test]
fn without_the_key_the_keys_are_listed_as_locked() {
    let dir = folder(
        "nokey",
        &Shape {
            key_file: false,
            vault: true,
            ..Shape::default()
        },
    );
    let p = read(&dir.join("old"), &FileKeys, &dir.join("work"))
        .unwrap()
        .preview();
    assert!(!p.key_found);
    assert_eq!(p.keys, 0);
    assert_eq!(p.keys_locked, ["custom", "opencode-go", "xai"]);
    assert!(p.vault_locked);
}

// FR-mig-2: a screen end says where the real data is
#[test]
fn a_screen_end_names_its_brain() {
    let dir = folder(
        "screen",
        &Shape {
            brain_id: Some("brain-7".into()),
            ..Shape::default()
        },
    );
    let p = read(&dir.join("old"), &FileKeys, &dir.join("work"))
        .unwrap()
        .preview();
    assert_eq!(p.screen_end.as_deref(), Some("brain-7"));
}

#[test]
fn a_folder_without_state_is_refused_with_a_code() {
    let dir = anybot_store::scratch::dir("legacy-read", "empty");
    let e = read(&dir, &FileKeys, &dir.join("w")).unwrap_err();
    assert_eq!(e.code(), "import_no_state");
    std::fs::write(dir.join("state.json"), "not json").unwrap();
    assert_eq!(
        read(&dir, &FileKeys, &dir.join("w")).unwrap_err().code(),
        "import_bad_state"
    );
}

// NFR-mig-3: a folder with 10,000 messages previews within 5 seconds
#[test]
fn ten_thousand_messages_preview_fast() {
    let dir = folder(
        "big",
        &Shape {
            rounds: 5000,
            ..Shape::default()
        },
    );
    let started = Instant::now();
    let p = read(&dir.join("old"), &FileKeys, &dir.join("work"))
        .unwrap()
        .preview();
    assert!(p.messages >= 10_000);
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
}
