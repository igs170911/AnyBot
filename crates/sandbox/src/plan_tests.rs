//! Tests of the allowed list the plan makes for Landlock.

use std::path::{Path, PathBuf};

use super::{Grant, plan, real};

fn tree(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/sandbox-tests")
        .join(format!("plan-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    for sub in ["home/work/src", "home/.ssh", "home/docs"] {
        std::fs::create_dir_all(d.join(sub)).unwrap();
    }
    for f in [
        "home/work/src/a.rs",
        "home/.ssh/id",
        "home/docs/n.txt",
        "home/rc",
    ] {
        std::fs::write(d.join(f), "x").unwrap();
    }
    std::fs::canonicalize(d).unwrap()
}

/// What the list lets through, Landlock's way: a rule covers everything under it.
fn may(rules: &[(PathBuf, Grant)], p: &Path, read: bool) -> bool {
    rules
        .iter()
        .filter(|(q, _)| p.starts_with(q))
        .any(|(_, g)| if read { g.read } else { g.write })
}

fn grant<'a>(rules: &'a [(PathBuf, Grant)], p: &Path) -> Option<&'a Grant> {
    rules.iter().find(|(q, _)| q == p).map(|(_, g)| g)
}

#[test]
fn a_path_that_is_not_there_resolves_through_its_nearest_existing_parent() {
    let d = tree("real");
    let link = d.join("link");
    std::os::unix::fs::symlink(d.join("home"), &link).unwrap();
    assert_eq!(real(&link.join("later/file")), d.join("home/later/file"));
}

#[test]
fn a_path_with_no_existing_parent_stays_as_it_is() {
    assert_eq!(real(Path::new("/")), PathBuf::from("/"));
    assert_eq!(
        real(Path::new("relative-ghost")),
        PathBuf::from("relative-ghost")
    );
}

#[test]
fn the_top_folder_may_always_be_listed_and_nothing_else_by_that_grant() {
    let d = tree("top");
    let rules = plan(&[], &[], &d.join("home/work"));
    let top = grant(&rules, Path::new("/")).unwrap();
    assert!(top.list && top.dir && !top.read && !top.write);
}

#[test]
fn a_denied_read_path_gets_no_grant_but_its_siblings_get_read() {
    let d = tree("noread");
    let h = d.join("home");
    let rules = plan(&[h.join(".ssh")], &[], &h.join("work"));
    assert!(grant(&rules, &h.join(".ssh")).is_none());
    let docs = grant(&rules, &h.join("docs")).unwrap();
    assert!(docs.read && docs.dir && !docs.write);
    let rc = grant(&rules, &h.join("rc")).unwrap();
    assert!(rc.read && !rc.dir);
}

#[test]
fn a_denied_write_path_stays_readable_but_gets_no_write() {
    let d = tree("nowrite");
    let h = d.join("home");
    let rules = plan(&[], &[h.join("docs")], &h.join("work"));
    assert!(may(&rules, &h.join("docs/n.txt"), true));
    assert!(!may(&rules, &h.join("docs/n.txt"), false));
    assert!(may(&rules, &h.join(".ssh/id"), false));
    assert!(grant(&rules, &h.join("docs")).is_none_or(|g| !g.write));
}

#[test]
fn a_denied_path_that_is_not_there_yet_is_still_left_out() {
    let d = tree("ghost");
    let h = d.join("home");
    let rules = plan(&[h.join("docs/future")], &[], &h.join("work"));
    assert!(grant(&rules, &h.join("docs/future")).is_none());
    assert!(
        grant(&rules, &h.join("docs")).is_none(),
        "docs is on the way: entry by entry"
    );
    assert!(grant(&rules, &h.join("docs/n.txt")).unwrap().read);
}

#[test]
fn a_denied_path_given_through_a_link_is_left_out_by_its_real_place() {
    let d = tree("linked");
    let h = d.join("home");
    std::os::unix::fs::symlink(h.join(".ssh"), d.join("alias")).unwrap();
    let rules = plan(&[d.join("alias")], &[], &h.join("work"));
    assert!(grant(&rules, &h.join(".ssh")).is_none());
}

#[test]
fn a_denied_file_in_the_work_folder_breaks_the_whole_grant_into_entries() {
    let d = tree("split-work");
    let w = d.join("home/work");
    let rules = plan(&[w.join("src/a.rs")], &[], &w);
    assert!(grant(&rules, &w).is_none_or(|g| !g.write));
    let src = grant(&rules, &w.join("src"));
    assert!(
        src.is_none(),
        "src holds the denied file, so only its entries are read"
    );
}

#[test]
fn a_work_folder_around_a_denied_path_is_not_granted_whole() {
    let d = tree("around-work");
    let h = d.join("home");
    let rules = plan(&[h.join("work")], &[], &h.join("work/src"));
    let w = grant(&rules, &h.join("work/src"));
    assert!(w.is_none_or(|g| !g.write), "{w:?}");
    assert!(!may(&rules, &h.join("work/src/a.rs"), true));
}

#[test]
fn a_work_folder_that_is_not_there_is_not_granted_whole() {
    let d = tree("nowork");
    let gone = d.join("home/gone");
    let rules = plan(&[], &[], &gone);
    assert!(grant(&rules, &gone).is_none());
}

#[test]
fn a_clean_work_folder_is_granted_read_and_write_as_a_whole() {
    let d = tree("whole");
    let w = d.join("home/work");
    let rules = plan(&[d.join("home/.ssh")], &[d.join("home/docs")], &w);
    let g = grant(&rules, &w).unwrap();
    assert!(g.read && g.write && g.dir);
}

#[test]
fn links_in_the_walk_are_not_granted_on_their_own() {
    let d = tree("walklink");
    let h = d.join("home");
    std::os::unix::fs::symlink(h.join("docs"), h.join("shortcut")).unwrap();
    let rules = plan(&[h.join(".ssh")], &[], &h.join("work"));
    assert!(grant(&rules, &h.join("shortcut")).is_none());
}
