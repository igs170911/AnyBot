//! Unit tests for `needs`.
use super::*;
use std::os::unix::fs::PermissionsExt;

fn root(name: &str) -> PathBuf {
    let d = anybot_store::scratch::path("tools-tests", &format!("needs-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn program(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn probe(r: &Path, os: &str, desktop: bool) -> Probe {
    Probe {
        root: r.join("root"),
        home: r.join("home"),
        os: os.into(),
        desktop,
    }
}

fn state(rep: &Report, id: &str) -> Option<State> {
    rep.items.iter().find(|f| f.id == id).map(|f| f.state)
}

// FR-br-1
#[test]
fn any_chromium_family_browser_is_used_when_there_is_no_chrome() {
    let r = root("brave");
    let p = probe(&r, "macos", true);
    assert_eq!(find_program("browser", &p), None);
    let brave = p
        .root
        .join("Applications/Brave Browser.app/Contents/MacOS/Brave Browser");
    program(&brave, "");
    assert_eq!(find_program("browser", &p), Some(brave));
    let linux = probe(&root("vivaldi"), "linux", true);
    program(&linux.root.join("usr/bin/vivaldi"), "");
    assert_eq!(
        find_program("browser", &linux),
        Some(linux.root.join("usr/bin/vivaldi"))
    );
}

// FR-br-1
#[test]
fn on_windows_chrome_is_used_and_else_the_edge_every_windows_has() {
    let p = probe(&root("windows"), "windows", true);
    let edge = p
        .root
        .join("Program Files (x86)/Microsoft/Edge/Application/msedge.exe");
    program(&edge, "");
    assert_eq!(find_program("browser", &p), Some(edge));
    let chrome = p
        .home
        .join("AppData/Local/Google/Chrome/Application/chrome.exe");
    program(&chrome, "");
    assert_eq!(find_program("browser", &p), Some(chrome));
}

// FR-set-34
#[test]
fn an_empty_computer_lacks_everything_on_its_list() {
    let r = root("empty");
    let rep = check(&probe(&r, "linux", true));
    assert_eq!(rep.manager, "");
    for id in [
        "browser",
        "libreoffice",
        "cjk_font",
        "atspi",
        "python",
        "python_libs",
    ] {
        assert_eq!(state(&rep, id), Some(State::Missing), "{id}");
    }
    assert!(rep.lacking().contains(&"browser"));
    // a server without a desktop is not asked for the desktop's things
    let rep = check(&probe(&r, "linux", false));
    assert_eq!(state(&rep, "atspi"), None);
    assert_eq!(state(&rep, "screen_driver"), None);
}

// FR-set-32
#[test]
fn programs_fonts_and_libraries_are_found_where_the_list_says() {
    let r = root("found");
    let p = probe(&r, "linux", true);
    program(&p.root.join("usr/bin/google-chrome"), "");
    program(&p.root.join("usr/lib/libreoffice/program/soffice"), "");
    program(&p.root.join("usr/libexec/at-spi-bus-launcher"), "");
    program(&p.root.join("usr/bin/apt-get"), "");
    let fonts = p.root.join("usr/share/fonts/opentype/noto");
    std::fs::create_dir_all(&fonts).unwrap();
    std::fs::write(fonts.join("NotoSansCJK-Regular.ttc"), "").unwrap();
    for m in ["pypdf", "pdfplumber", "openpyxl", "docx", "pptx"] {
        std::fs::create_dir_all(python_lib_dir(&p.home).join(m)).unwrap();
    }
    let rep = check(&p);
    assert_eq!(rep.manager, "apt-get");
    for id in ["browser", "libreoffice", "cjk_font", "atspi", "python_libs"] {
        assert_eq!(state(&rep, id), Some(State::Ok), "{id}");
    }
    assert!(rep.items[0].at.ends_with("usr/bin/google-chrome"));
    // Chromium comes before Chrome
    program(&p.home.join(".local/bin/chromium"), "");
    assert_eq!(
        find_program("browser", &p),
        Some(p.home.join(".local/bin/chromium"))
    );
    assert_eq!(find_program("cjk_font", &p), None);
    // soffice before libreoffice, then in the order of the folders
    program(&p.root.join("usr/bin/libreoffice"), "");
    assert_eq!(
        find_program("libreoffice", &p),
        Some(p.root.join("usr/lib/libreoffice/program/soffice"))
    );
    program(&p.root.join("usr/bin/soffice"), "");
    assert_eq!(
        find_program("libreoffice", &p),
        Some(p.root.join("usr/bin/soffice"))
    );
}

// FR-set-34
#[test]
fn python_is_old_or_missing_by_what_it_answers() {
    let r = root("python");
    let p = probe(&r, "macos", false);
    let py = p.root.join("usr/bin/python3");
    program(&py, "#!/bin/sh\necho 3.12.4\n");
    let rep = check(&p);
    let f = rep.items.iter().find(|f| f.id == "python").unwrap();
    assert_eq!((f.state, f.version.as_str()), (State::Ok, "3.12.4"));
    program(&py, "#!/bin/sh\necho 3.8.10\n");
    assert_eq!(state(&check(&p), "python"), Some(State::Old));
    // no ensurepip: the script fails
    program(&py, "#!/bin/sh\nexit 1\n");
    assert_eq!(state(&check(&p), "python"), Some(State::Missing));
}

#[test]
fn brew_is_a_mac_manager_and_a_state_can_be_put_in() {
    let r = root("brew");
    let mut p = probe(&r, "linux", true);
    program(&p.root.join("opt/homebrew/bin/brew"), "");
    assert_eq!(manager(&p), None);
    p.os = "macos".into();
    assert_eq!(manager(&p), Some("brew"));
    let mut rep = check(&p);
    assert_eq!(state(&rep, "screen_driver"), Some(State::Ok));
    rep.set("screen_driver", State::Missing);
    assert_eq!(state(&rep, "screen_driver"), Some(State::Missing));
    let back: Report = serde_json::from_str(&serde_json::to_string(&rep).unwrap()).unwrap();
    assert_eq!(back, rep);
    assert!(at_least("3.10.1", (3, 9)) && !at_least("2.7", (3, 9)));
}

// the sandbox external agents run their commands in: it has to start, not only be there
#[test]
fn the_agent_sandbox_counts_only_when_bubblewrap_can_start_it() {
    let r = root("sandbox");
    let p = probe(&r, "linux", false);
    assert_eq!(state(&check(&p), "agent_sandbox"), Some(State::Missing));
    let bwrap = p.root.join("usr/bin/bwrap");
    // there, but refused (what Ubuntu's AppArmor does)
    program(
        &bwrap,
        "#!/bin/sh\necho 'bwrap: setting up uid map: Permission denied' >&2\nexit 1\n",
    );
    assert_eq!(state(&check(&p), "agent_sandbox"), Some(State::Missing));
    assert!(!sandbox_works(&p));
    program(&bwrap, "#!/bin/sh\nexit 0\n");
    assert_eq!(state(&check(&p), "agent_sandbox"), Some(State::Ok));
    assert_eq!(
        state(&check(&probe(&r, "macos", false)), "agent_sandbox"),
        None
    );
}

// FR-set-32
#[test]
fn node_counts_only_when_new_enough_and_with_its_npx() {
    let p = probe(&root("node"), "linux", false);
    let of = |p: &Probe| check(p).items.into_iter().find(|f| f.id == "node").unwrap();
    assert_eq!(of(&p).state, State::Missing);
    // Ubuntu's own: too old for what connects Claude Code
    let system = p.root.join("usr/bin");
    program(&system.join("node"), "#!/bin/sh\necho v18.19.1\n");
    assert_eq!(of(&p).state, State::Missing, "no npx beside it");
    program(&system.join("npx"), "");
    let old = of(&p);
    assert_eq!((old.state, old.version.as_str()), (State::Old, "18.19.1"));
    // the one AnyBot puts in
    let own = p.home.join("AnyBot/.tools/node/bin");
    program(&own.join("node"), "#!/bin/sh\necho v24.1.0\n");
    program(&own.join("npx"), "");
    let new = of(&p);
    assert_eq!((new.state, new.version.as_str()), (State::Ok, "24.1.0"));
}
