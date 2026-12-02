//! Tests of long output: short text stays, long text is cut with a way back to the whole.

use std::time::{Duration, SystemTime};

use super::{
    BLOB_ID_BASE, HALF, MAX_CHARS, blobs, for_model, legacy_dir, newest, read_stored, sweep_dir,
    sweep_legacy_outputs,
};
use crate::tests::rig::{Rig, rig};
use crate::words;
use anybot_store::BLOB_KEEP;

fn long(n: usize) -> String {
    (0..n)
        .map(|i| char::from(b'a' + u8::try_from(i % 26).unwrap()))
        .collect()
}

fn id_of(text: &str) -> u64 {
    let at = text.find("編號 #").unwrap() + "編號 #".len();
    text[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

async fn cut(r: &Rig, text: &str) -> String {
    for_model(&r.db, text)
}

// FR-files-10
#[test]
fn the_newest_part_is_cut_at_a_character() {
    assert_eq!(newest("hello", 10), "hello");
    assert_eq!(newest("hello", 3), "llo");
    assert_eq!(
        newest("aéb", 2),
        "b",
        "a cut inside é moves on to the next character"
    );
    assert_eq!(newest("", 0), "");
}

#[tokio::test]
async fn output_within_the_limit_is_given_whole_and_nothing_is_kept() {
    let r = rig("out-short").await;
    let text = long(MAX_CHARS);
    assert_eq!(cut(&r, &text).await, text);
    assert!(!blobs(&r.db).exists());
}

// FR-files-9
#[tokio::test]
async fn long_output_keeps_head_and_tail_and_names_where_the_whole_is() {
    let r = rig("out-long").await;
    let text = long(MAX_CHARS + 1000);
    let got = cut(&r, &text).await;
    assert!(got.starts_with(&text[..HALF]));
    assert!(got.ends_with(&text[text.len() - HALF..]));
    let id = id_of(&got);
    assert!(id >= BLOB_ID_BASE, "a blob id: {id}");
    assert!(
        got.contains(&words::cut_notice(1000, MAX_CHARS + 1000, id, HALF)),
        "{}",
        &got[HALF..HALF + 300]
    );
}

#[tokio::test]
async fn the_same_output_is_kept_once_under_the_same_id() {
    let r = rig("out-ids").await;
    let text = long(MAX_CHARS + 5);
    let a = id_of(&cut(&r, &text).await);
    let b = id_of(&cut(&r, &text).await);
    assert_eq!(a, b, "same content, same blob");
    let other = id_of(&cut(&r, &long(MAX_CHARS + 6)).await);
    assert_ne!(a, other);
}

#[tokio::test]
async fn characters_are_counted_not_bytes() {
    let r = rig("out-chars").await;
    let text = "字".repeat(MAX_CHARS);
    assert_eq!(
        cut(&r, &text).await,
        text,
        "20000 characters are still within the limit"
    );
    let more = "字".repeat(MAX_CHARS + 2);
    let got = cut(&r, &more).await;
    assert!(got.contains("中間省略了 2 字"), "{}", got.len());
}

#[tokio::test]
async fn the_stored_output_is_read_back_in_pages() {
    let r = rig("out-page").await;
    let text = long(MAX_CHARS * 2 + 500);
    let id = id_of(&cut(&r, &text).await);
    let first = read_stored(&r.db, id, 0).unwrap();
    assert!(first.starts_with(&text[..MAX_CHARS]));
    assert!(first.ends_with(&words::result_more(MAX_CHARS + 500, MAX_CHARS)));
    let last = read_stored(&r.db, id, MAX_CHARS * 2).unwrap();
    assert_eq!(last, text[MAX_CHARS * 2..]);
    assert_eq!(
        read_stored(&r.db, id, MAX_CHARS * 3).unwrap(),
        "",
        "past the end is empty"
    );
}

#[tokio::test]
async fn an_unknown_id_reads_nothing() {
    let r = rig("out-unknown").await;
    assert!(read_stored(&r.db, 42, 0).is_none());
    assert!(read_stored(&r.db, BLOB_ID_BASE + 7, 0).is_none());
}

#[tokio::test]
async fn outputs_kept_before_blobs_are_read_back_by_their_old_id() {
    let r = rig("out-legacy").await;
    std::fs::create_dir_all(legacy_dir(&r.db)).unwrap();
    std::fs::write(legacy_dir(&r.db).join("1000000001.txt"), "old output").unwrap();
    assert_eq!(read_stored(&r.db, 1_000_000_001, 0).unwrap(), "old output");
}

#[tokio::test]
async fn old_outputs_from_before_blobs_are_swept_after_the_blob_keep() {
    let r = rig("out-sweep").await;
    assert_eq!(sweep_legacy_outputs(&r.db), 0, "no folder, nothing to do");
    let dir = legacy_dir(&r.db);
    std::fs::create_dir_all(&dir).unwrap();
    let (old, fresh) = (dir.join("1.txt"), dir.join("2.txt"));
    std::fs::write(&old, "old").unwrap();
    std::fs::write(&fresh, "fresh").unwrap();
    let file = std::fs::File::options().write(true).open(&old).unwrap();
    file.set_modified(SystemTime::now() - BLOB_KEEP - Duration::from_secs(60))
        .unwrap();
    drop(file);
    assert_eq!(sweep_legacy_outputs(&r.db), 1);
    assert!(!old.exists(), "the old one is gone");
    assert!(fresh.exists(), "the recent one stays");
    assert_eq!(sweep_dir(&dir, Duration::ZERO), 1, "keep 0 sweeps the rest");
}

#[tokio::test]
async fn when_nothing_can_be_stored_the_cut_says_so() {
    let r = rig("out-unsaved").await;
    // a plain file where the folder has to be
    std::fs::write(blobs(&r.db), "in the way").unwrap();
    let text = long(MAX_CHARS + 10);
    let got = cut(&r, &text).await;
    assert!(
        got.contains(&words::cut_notice_unsaved(10)),
        "{}",
        &got[HALF..HALF + 100]
    );
}
