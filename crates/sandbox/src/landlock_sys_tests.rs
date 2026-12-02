//! Tests of the Landlock rights a grant turns into (nothing here restricts the test process).

use landlock::{AccessFs, BitFlags};

use super::{available, rights};
use crate::jail::Engine;
use crate::plan::Grant;

fn g(read: bool, write: bool, list: bool, dir: bool) -> Grant {
    Grant {
        read,
        write,
        list,
        dir,
    }
}

#[test]
fn a_grant_of_nothing_has_no_rights() {
    assert!(rights(Grant::default()).is_empty());
}

#[test]
fn a_readable_folder_can_be_read_listed_and_run_from() {
    let r = rights(g(true, false, false, true));
    assert!(r.contains(AccessFs::ReadFile | AccessFs::ReadDir | AccessFs::Execute));
    assert!(!r.intersects(AccessFs::WriteFile | AccessFs::MakeReg | AccessFs::RemoveFile));
}

#[test]
fn a_writable_folder_can_make_remove_and_write_but_not_read() {
    let r = rights(g(false, true, false, true));
    assert!(r.contains(AccessFs::WriteFile | AccessFs::MakeReg | AccessFs::MakeDir));
    assert!(r.contains(AccessFs::RemoveFile | AccessFs::RemoveDir));
    assert!(!r.intersects(AccessFs::ReadFile | AccessFs::ReadDir));
}

#[test]
fn a_list_only_folder_can_show_names_and_nothing_else() {
    let r = rights(g(false, false, true, true));
    assert_eq!(r, BitFlags::from(AccessFs::ReadDir));
}

#[test]
fn a_file_grant_drops_the_folder_only_rights() {
    let r = rights(g(true, true, true, false));
    assert!(r.contains(AccessFs::ReadFile | AccessFs::WriteFile | AccessFs::Execute));
    assert!(!r.intersects(AccessFs::ReadDir | AccessFs::MakeReg | AccessFs::MakeDir));
    assert!(!r.intersects(AccessFs::RemoveFile | AccessFs::RemoveDir));
}

#[test]
fn listing_a_plain_file_grants_nothing() {
    assert!(rights(g(false, false, true, false)).is_empty());
}

#[test]
fn availability_agrees_with_what_detection_picks() {
    let engine = Engine::detect("launcher".into());
    assert_eq!(available(), matches!(engine, Engine::Landlock { .. }));
}
