//! The rules turned into a list, a profile and a command line (nothing is started).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::jail::{Engine, Jail};
use super::plan::{Grant, plan};
use super::spec::Spec;
use super::{expand, profile};
use anybot_core::SandboxRules;
use anybot_tools::{Closed, Hide, Sandbox, SandboxCall};

/// A fresh tree under `target/` (never the real home folder).
fn tree(name: &str) -> PathBuf {
    let d = anybot_store::scratch::path("sandbox-tests", name);
    for sub in [
        "home/.ssh",
        "home/.config/gh",
        "home/.config/nvim",
        "home/Documents",
        "home/work/src",
        "home/work/node_modules/x",
    ] {
        std::fs::create_dir_all(d.join(sub)).unwrap();
    }
    for f in [
        "home/.bashrc",
        "home/.ssh/id_rsa",
        "home/work/.env",
        "home/work/src/a.rs",
        "home/work/src/key.pem",
        "home/work/node_modules/x/.env",
        "home/Documents/n.txt",
    ] {
        std::fs::write(d.join(f), "x").unwrap();
    }
    std::fs::canonicalize(d).unwrap()
}

fn pats(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

/// What a list of rules lets through (Landlock's way: a rule covers everything under it).
fn may(rules: &[(PathBuf, Grant)], p: &Path, read: bool) -> bool {
    rules
        .iter()
        .filter(|(q, _)| p.starts_with(q))
        .any(|(_, g)| if read { g.read } else { g.write })
}

#[test]
fn a_folder_pattern_is_the_folder_and_a_name_pattern_is_searched() {
    let d = tree("expand");
    let h = d.join("home");
    let s = |p: &str| format!("{}/{p}", h.display());
    let got = expand::paths(&pats(&[&s(".ssh/**"), &s("work/.env")]), &[]);
    assert_eq!(got, [h.join(".ssh"), h.join("work/.env")]);
    let search = [h.join("work"), h.clone()];
    let got = expand::paths(&pats(&["**/.env*", "**/*.pem"]), &search);
    // node_modules is never searched
    assert_eq!(got, [h.join("work/.env"), h.join("work/src/key.pem")]);
    let got = expand::paths(&pats(&[&s("work/src/*.pem")]), &[]);
    assert_eq!(got, [h.join("work/src/key.pem")]);
}

#[test]
fn the_list_leaves_out_what_is_denied() {
    let d = tree("plan");
    let h = d.join("home");
    let denied = [h.join(".ssh"), h.join("work/.env")];
    let rules = plan(&denied, &[h.join(".config/gh")], &h.join("work"));
    assert!(!may(&rules, &h.join(".ssh/id_rsa"), true));
    assert!(!may(&rules, &h.join("work/.env"), true));
    assert!(may(&rules, &h.join("work/src/a.rs"), true));
    assert!(may(&rules, &h.join("Documents/n.txt"), true));
    assert!(may(&rules, &h.join(".bashrc"), true));
    // written: the folder that is only unwritable is read-only for the command
    assert!(!may(&rules, &h.join(".config/gh/hosts.yml"), false));
    assert!(may(&rules, &h.join(".config/nvim/init.lua"), false));
    // the work folder holds a denied file, so it is no longer granted whole
    assert!(may(&rules, &h.join("work/src/a.rs"), false));
    assert!(may(&rules, Path::new("/usr/bin/sh"), true));
    // names can be listed from the top
    assert!(rules.iter().any(|(p, g)| p == Path::new("/") && g.list));
}

#[test]
fn a_work_folder_without_denied_files_is_granted_whole() {
    let d = tree("whole");
    let h = d.join("home");
    let rules = plan(&[h.join(".ssh")], &[], &h.join("work"));
    let w = rules.iter().find(|(p, _)| *p == h.join("work")).unwrap();
    assert!(w.1.read && w.1.write && w.1.dir);
}

#[test]
fn the_arguments_go_there_and_back() {
    let spec = Spec {
        deny_read: pats(&["/h/.ssh/**", "**/.env*"]),
        deny_write: pats(&["/h/.bashrc"]),
        work: "/h/w".into(),
        home: "/h".into(),
        boxed: false,
    };
    let mut args: Vec<OsString> = spec.to_args().into_iter().map(Into::into).collect();
    args.extend(["--", "/bin/sh", "-c", "echo hi"].map(OsString::from));
    let (back, program) = Spec::from_args(&args).unwrap();
    assert_eq!(back, spec);
    assert_eq!(program, ["/bin/sh", "-c", "echo hi"].map(OsString::from));
    assert!(Spec::from_args(&[OsString::from("-R"), "x".into()]).is_err());
    assert!(Spec::from_args(&[OsString::from("--")]).is_err());
}

// FR-gate-17, NFR-files-8
#[test]
fn the_mac_profile_denies_the_paths() {
    let p = profile(
        &pats(&["/h/.ssh/**", "**/.env*", "/h/a?.key"]),
        &pats(&["/h/.bashrc", "/h/x\"y"]),
    );
    assert!(p.starts_with("(version 1)\n(allow default)\n"));
    assert!(p.contains("(deny file-read*\n  (subpath \"/h/.ssh\")"));
    assert!(p.contains(r#"(regex #"^(.*/)?\.env[^/]*(/.*)?$")"#));
    assert!(p.contains(r#"(regex #"^/h/a[^/]\.key(/.*)?$")"#));
    assert!(p.contains("(deny file-write*\n  (subpath \"/h/.bashrc\")"));
    assert!(p.contains(r#"(subpath "/h/x\"y")"#));
    assert!(!profile(&[], &pats(&["/a"])).contains("file-read"));
}

// NFR-files-8
/// `scripts/mac-sandbox-check.py` builds its profile with a copy of
/// [`profile`]; the check on the Mac only means something while they agree.
#[test]
fn the_mac_check_script_builds_the_same_profile() {
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/mac-sandbox-check.py");
    let read = [
        "/h/.ssh/**",
        "**/.env*",
        "/h/a?.key",
        "/h/d ir/*.pem",
        "/h/x\"y/**",
    ];
    let write = ["/h/.bashrc", "/h/data/**", "~/odd(1)+[x]"];
    let mut cmd = std::process::Command::new("python3");
    cmd.arg("-I").arg(&script).arg("--print-profile");
    for p in read {
        cmd.args(["-R", p]);
    }
    for p in write {
        cmd.args(["-W", p]);
    }
    let Ok(out) = cmd.output() else {
        eprintln!("SKIPPED: no python3 here");
        return;
    };
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let theirs = String::from_utf8(out.stdout).unwrap();
    assert_eq!(theirs, profile(&pats(&read), &pats(&write)));
}

struct Fixed(SandboxRules, Vec<(String, String)>);

impl Closed for Fixed {
    fn closed(&self, _: i64) -> SandboxRules {
        self.0.clone()
    }
    fn names(&self, _: i64) -> Vec<(String, String)> {
        self.1.clone()
    }
}

fn jail(engine: Engine, read: &[&str]) -> Jail {
    let rules = SandboxRules {
        deny_read: pats(read),
        deny_write: Vec::new(),
    };
    let names = ["~/.ssh/**", "a", "b", "c"]
        .map(|n| (n.to_owned(), format!("/h/{}", n.trim_start_matches("~/"))))
        .to_vec();
    Jail::new(engine, Arc::new(Fixed(rules, names)), "/h".into())
}

fn call() -> SandboxCall<'static> {
    SandboxCall {
        bot_id: 1,
        work_dir: Path::new("/h/w"),
        output: "",
    }
}

fn sh() -> Vec<String> {
    ["/bin/sh", "-c", "ls"].map(String::from).to_vec()
}

#[test]
fn a_command_starts_behind_the_launcher() {
    let l = Engine::Landlock {
        launcher: "/x/anybot".into(),
    };
    let argv = jail(l, &["/h/.ssh/**"]).wrap(&call(), sh());
    assert_eq!(argv[..3], ["/x/anybot", "__anybot_sandbox", "-R"]);
    assert_eq!(argv[argv.len() - 3..], sh()[..]);
    assert!(argv.contains(&"--".to_owned()) && argv.contains(&"/h/w".to_owned()));
    let mac = jail(Engine::SandboxExec, &["/h/.ssh/**"]).wrap(&call(), sh());
    assert_eq!(mac[..2], ["/usr/bin/sandbox-exec", "-p"]);
    assert!(mac[2].contains("/h/.ssh"));
}

#[test]
fn nothing_closed_or_no_engine_leaves_the_command_alone() {
    let l = Engine::Landlock {
        launcher: "/x/anybot".into(),
    };
    assert_eq!(jail(l, &[]).wrap(&call(), sh()), sh());
    assert_eq!(jail(Engine::None, &["/a"]).wrap(&call(), sh()), sh());
    assert!(jail(Engine::None, &["/a"]).blame(&call()).is_none());
    assert!(jail(Engine::SandboxExec, &[]).blame(&call()).is_none());
}

#[test]
fn the_blame_names_the_rules() {
    let b = jail(Engine::SandboxExec, &["/a"]).blame(&call()).unwrap();
    assert_eq!(b, "規則『~/.ssh/**、a、b…』");
}

#[test]
fn the_blame_names_the_rule_whose_path_was_printed() {
    let j = jail(Engine::SandboxExec, &["/a"]);
    let call = SandboxCall {
        output: "cat: /h/.ssh/id_rsa: Permission denied",
        ..call()
    };
    assert_eq!(j.blame(&call).unwrap(), "規則『~/.ssh/**』");
    let call = SandboxCall {
        output: "sh: /h/b: Permission denied",
        ..call
    };
    assert_eq!(
        j.blame(&call).unwrap(),
        "規則『b』",
        "relative: from /h/w? no"
    );
}

#[test]
fn listings_do_not_show_what_cannot_be_read() {
    let j = jail(Engine::None, &["/h/.ssh/**", "**/.env*"]);
    assert!(j.hidden(1, Path::new("/h/.ssh")));
    assert!(j.hidden(1, Path::new("/h/.ssh/id_rsa")));
    assert!(j.hidden(1, Path::new("/h/w/.env.local")));
    assert!(!j.hidden(1, Path::new("/h/w/a.rs")));
}

/// The page 「安全」 says in words how this machine keeps commands in, by this code: both languages must know it.
#[test]
fn every_way_of_keeping_commands_in_has_its_words_on_the_page() {
    let landlock = Engine::Landlock {
        launcher: "/usr/bin/anybot".into(),
    };
    let pages = [
        include_str!("../../../web/src/i18n/zh/system.ts"),
        include_str!("../../../web/src/i18n/en/system.ts"),
    ];
    for (engine, keeps) in [
        (landlock, true),
        (Engine::SandboxExec, true),
        (Engine::None, false),
    ] {
        assert_eq!(
            (engine.available(), engine.code() != "none"),
            (keeps, keeps)
        );
        // without a sandbox the page says 「這台沒有沙盒」 instead
        let key = if keeps { engine.code() } else { "missing" };
        let key = format!("    {key}:");
        assert!(pages.iter().all(|p| p.contains(&key)), "{key}");
    }
}
