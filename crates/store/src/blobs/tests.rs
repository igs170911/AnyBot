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

// #687: a blob is kept compressed when that makes it smaller, and reads back whole
#[test]
fn blobs_are_kept_compressed_and_read_back_whole() {
    let d = dir("packed");
    let text = "a line of tool output\n".repeat(2000);
    let h = put_blob_in(&d, text.as_bytes()).unwrap();
    let on_disk = std::fs::read(d.join(&h[..2]).join(&h)).unwrap();
    assert!(on_disk.len() * 5 < text.len(), "{}", on_disk.len());
    assert_eq!(get_blob_in(&d, &h).unwrap(), text.as_bytes());
    // random bytes do not get smaller: kept as they are
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let noise: Vec<u8> = (0..4000)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect();
    let n = put_blob_in(&d, &noise).unwrap();
    assert!(std::fs::read(d.join(&n[..2]).join(&n)).unwrap() == noise);
    // content that starts like a compressed file is still given back as it was
    let odd = b"ABZ1 this is plain text that only starts like our magic".to_vec();
    let o = put_blob_in(&d, &odd).unwrap();
    assert_eq!(get_blob_in(&d, &o).unwrap(), odd);
}

// #687: blobs written plain before are compressed by the upkeep, keeping the time they expire by
#[test]
fn old_plain_blobs_are_compressed_and_keep_their_age() {
    let d = dir("pack-old");
    let text = "x y z ".repeat(5000);
    let h = crate::files::sha_hex(text.as_bytes());
    let file = d.join(&h[..2]).join(&h);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, &text).unwrap();
    let old = SystemTime::now() - Duration::from_secs(10 * 86_400);
    std::fs::File::options()
        .append(true)
        .open(&file)
        .unwrap()
        .set_modified(old)
        .unwrap();
    assert_eq!(
        get_blob_in(&d, &h).unwrap(),
        text.as_bytes(),
        "readable before"
    );
    assert_eq!(pack_blobs_in(&d, 100), 1);
    assert!(std::fs::metadata(&file).unwrap().len() < 1000);
    assert_eq!(get_blob_in(&d, &h).unwrap(), text.as_bytes());
    let aged = std::fs::metadata(&file).unwrap().modified().unwrap();
    assert!(aged.duration_since(old).unwrap_or_default() < Duration::from_secs(2));
    assert_eq!(pack_blobs_in(&d, 100), 0, "nothing more to do");
}
