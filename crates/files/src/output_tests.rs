//! Tests of long output: short text stays, long text is cut with a way back to the whole.

use std::time::{Duration, SystemTime};

use super::{FIRST_ID, HALF, KEEP, MAX_CHARS, dir, for_model, newest, read_stored};
use crate::tests::rig::{Rig, rig};
use crate::words;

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
    assert!(!dir(&r.db).exists());
}

#[tokio::test]
async fn long_output_keeps_head_and_tail_and_names_where_the_whole_is() {
    let r = rig("out-long").await;
    let text = long(MAX_CHARS + 1000);
    let got = cut(&r, &text).await;
    assert!(got.starts_with(&text[..HALF]));
    assert!(got.ends_with(&text[text.len() - HALF..]));
    assert!(
        got.contains(&words::cut_notice(1000, MAX_CHARS + 1000, FIRST_ID, HALF)),
        "{}",
        &got[HALF..HALF + 300]
    );
    assert_eq!(
        std::fs::read_to_string(dir(&r.db).join(format!("{FIRST_ID}.txt"))).unwrap(),
        text
    );
}

#[tokio::test]
async fn each_cut_output_gets_the_next_id() {
    let r = rig("out-ids").await;
    let text = long(MAX_CHARS + 5);
    let a = id_of(&cut(&r, &text).await);
    let b = id_of(&cut(&r, &text).await);
    assert_eq!((a, b), (FIRST_ID, FIRST_ID + 1));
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
}

#[tokio::test]
async fn output_older_than_a_week_is_swept_when_the_next_one_is_kept() {
    let r = rig("out-sweep").await;
    let text = long(MAX_CHARS + 5);
    let old = id_of(&cut(&r, &text).await);
    let newer = id_of(&cut(&r, &text).await);
    let path = dir(&r.db).join(format!("{old}.txt"));
    let file = std::fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(SystemTime::now() - KEEP - Duration::from_secs(60))
        .unwrap();
    drop(file);
    let fresh = id_of(&cut(&r, &text).await);
    assert!(!path.exists(), "the old one is gone");
    assert!(
        read_stored(&r.db, newer, 0).is_some(),
        "the recent one stays"
    );
    assert_eq!(fresh, newer + 1);
}

#[tokio::test]
async fn when_nothing_can_be_stored_the_cut_says_so() {
    let r = rig("out-unsaved").await;
    // a plain file where the folder has to be
    std::fs::write(dir(&r.db), "in the way").unwrap();
    let text = long(MAX_CHARS + 10);
    let got = cut(&r, &text).await;
    assert!(
        got.contains(&words::cut_notice_unsaved(10)),
        "{}",
        &got[HALF..HALF + 100]
    );
}
