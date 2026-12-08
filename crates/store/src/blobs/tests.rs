//! Unit tests for `blobs`.
use std::time::{Duration, SystemTime};

use super::*;

fn dir(name: &str) -> PathBuf {
    crate::test_support::temp_dir(&format!("blobs-{name}")).join("blobs")
}

// FR-act-3
#[test]
fn same_content_is_kept_once() {
    let d = dir("once");
    let a = put_blob_in(&d, b"hello world").unwrap();
    let b = put_blob_in(&d, b"hello world").unwrap();
    assert_eq!(a, b);
    assert!(is_blob_hash(&a));
    let files: Vec<_> = std::fs::read_dir(d.join(&a[..2])).unwrap().collect();
    assert_eq!(files.len(), 1);
    assert_eq!(get_blob_in(&d, &a).unwrap(), b"hello world");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn unknown_or_bad_names_read_nothing() {
    let d = dir("bad");
    assert!(get_blob_in(&d, &"0".repeat(64)).is_none());
    assert!(get_blob_in(&d, "../../etc/passwd").is_none());
    assert!(find_blob_in(&d, "zz").is_none());
}

#[test]
fn finds_a_blob_by_the_start_of_its_name() {
    let d = dir("find");
    let h = put_blob_in(&d, b"some output").unwrap();
    assert_eq!(find_blob_in(&d, &h[..10]).as_deref(), Some(h.as_str()));
    assert!(find_blob_in(&d, "f").is_none());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn old_blobs_are_swept_and_new_ones_stay() {
    let d = dir("sweep");
    let old = put_blob_in(&d, b"old").unwrap();
    let new = put_blob_in(&d, b"new").unwrap();
    let long_ago = SystemTime::now() - Duration::from_secs(31 * 24 * 3600);
    std::fs::File::options()
        .append(true)
        .open(d.join(&old[..2]).join(&old))
        .unwrap()
        .set_modified(long_ago)
        .unwrap();
    assert_eq!(sweep_blobs_in(&d, BLOB_KEEP), 1);
    assert!(get_blob_in(&d, &old).is_none());
    assert!(get_blob_in(&d, &new).is_some());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn writing_again_keeps_it_another_period() {
    let d = dir("touch");
    let h = put_blob_in(&d, b"reused").unwrap();
    let file = d.join(&h[..2]).join(&h);
    let long_ago = SystemTime::now() - Duration::from_secs(31 * 24 * 3600);
    std::fs::File::options()
        .append(true)
        .open(&file)
        .unwrap()
        .set_modified(long_ago)
        .unwrap();
    put_blob_in(&d, b"reused").unwrap();
    assert_eq!(sweep_blobs_in(&d, BLOB_KEEP), 0);
    assert!(get_blob_in(&d, &h).is_some());
    let _ = std::fs::remove_dir_all(&d);
}
