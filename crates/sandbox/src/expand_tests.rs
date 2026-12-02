//! Tests of how gate patterns become the paths that exist now.

use std::path::{Path, PathBuf};

use super::{BUDGET, paths, split};

fn tree(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/sandbox-tests")
        .join(format!("expand-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn touch(root: &Path, rel: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, "x").unwrap();
}

fn one(p: &str) -> Vec<String> {
    vec![p.to_owned()]
}

#[test]
fn a_pattern_without_wildcard_is_its_own_path() {
    assert_eq!(split("/a/b/c"), (PathBuf::from("/a/b/c"), false));
}

#[test]
fn a_closing_double_star_stands_for_the_folder() {
    assert_eq!(split("/a/b/**"), (PathBuf::from("/a/b"), false));
}

#[test]
fn a_wildcard_in_the_middle_needs_a_search_below_the_folder_before_it() {
    assert_eq!(split("/a/*/c"), (PathBuf::from("/a"), true));
    assert_eq!(split("/a/**/c"), (PathBuf::from("/a"), true));
    assert_eq!(split("/a/b*"), (PathBuf::from("/a"), true));
}

#[test]
fn a_pattern_that_starts_with_a_wildcard_has_no_folder() {
    assert_eq!(split("**/.env*"), (PathBuf::new(), true));
    assert_eq!(split("/**/x"), (PathBuf::from("/"), true));
}

#[test]
fn an_empty_pattern_names_nothing() {
    assert!(paths(&one(""), &[]).is_empty());
}

#[test]
fn a_plain_path_is_returned_even_when_it_is_not_there() {
    let d = tree("plain");
    let ghost = d.join("not/here");
    let got = paths(&one(&ghost.to_string_lossy()), &[]);
    assert_eq!(got, vec![ghost]);
}

#[test]
fn a_leading_wildcard_pattern_is_searched_in_the_given_folders_only() {
    let d = tree("search");
    touch(&d, "in/work/.env");
    touch(&d, "out/.env");
    let got = paths(&one("**/.env*"), &[d.join("in")]);
    assert_eq!(got, vec![d.join("in/work/.env")]);
}

#[test]
fn a_name_pattern_with_a_folder_is_searched_from_that_folder() {
    let d = tree("prefixed");
    touch(&d, "keys/a.pem");
    touch(&d, "keys/deep/b.pem");
    touch(&d, "keys/c.txt");
    touch(&d, "other/d.pem");
    let pattern = format!("{}/keys/**/*.pem", d.display());
    let got = paths(&one(&pattern), &[d.join("other")]);
    assert_eq!(got, vec![d.join("keys/a.pem"), d.join("keys/deep/b.pem")]);
}

#[test]
fn big_folders_are_not_searched() {
    let d = tree("skipped");
    for dir in ["node_modules", "target", ".git", ".cache"] {
        touch(&d, &format!("{dir}/x/.env"));
    }
    touch(&d, "src/.env");
    let got = paths(&one("**/.env"), std::slice::from_ref(&d));
    assert_eq!(got, vec![d.join("src/.env")]);
}

#[test]
fn links_are_not_followed_while_searching() {
    let d = tree("links");
    touch(&d, "real/.env");
    std::fs::create_dir_all(d.join("work")).unwrap();
    std::os::unix::fs::symlink(d.join("real"), d.join("work/link")).unwrap();
    let got = paths(&one("**/.env"), &[d.join("work")]);
    assert!(got.is_empty(), "{got:?}");
    let got = paths(&one("**/.env"), &[d.join("real")]);
    assert_eq!(got, vec![d.join("real/.env")]);
}

#[test]
fn a_match_is_listed_once_even_from_overlapping_search_folders() {
    let d = tree("overlap");
    touch(&d, "a/b/secret.key");
    let got = paths(&one("**/*.key"), &[d.clone(), d.join("a")]);
    assert_eq!(got, vec![d.join("a/b/secret.key")]);
}

#[test]
fn results_come_back_sorted() {
    let d = tree("sorted");
    for f in ["z/.env", "a/.env", "m/.env"] {
        touch(&d, f);
    }
    let got = paths(&one("**/.env"), std::slice::from_ref(&d));
    let mut want = got.clone();
    want.sort();
    assert_eq!(got.len(), 3);
    assert_eq!(got, want);
}

#[test]
fn a_missing_search_folder_finds_nothing() {
    let d = tree("missing");
    assert!(paths(&one("**/.env"), &[d.join("nope")]).is_empty());
}

#[test]
fn the_search_stops_when_the_budget_is_spent() {
    let d = tree("budget");
    for i in 0..BUDGET + 100 {
        touch(&d, &format!("many/f{i}.pem"));
    }
    let got = paths(&one("**/*.pem"), std::slice::from_ref(&d));
    assert_eq!(got.len(), BUDGET - 1, "the folder itself costs one entry");
}

#[test]
fn the_budget_is_shared_by_all_patterns_of_one_command() {
    let d = tree("shared");
    for i in 0..BUDGET {
        touch(&d, &format!("many/f{i}.pem"));
    }
    touch(&d, "late/a.key");
    let both = vec!["**/*.pem".to_owned(), "**/*.key".to_owned()];
    let got = paths(&both, &[d.join("many"), d.join("late")]);
    assert_eq!(
        got.len(),
        BUDGET,
        "the second pattern finds nothing: {}",
        got.len()
    );
}
