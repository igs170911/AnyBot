//! The pure parts of an own desktop, and (`real_`) one started on this computer's Xvfb.

use super::*;

fn folder(name: &str, files: &[&str]) -> PathBuf {
    let dir = anybot_store::scratch::path("screen-tests", name);
    let _ = std::fs::create_dir_all(&dir);
    for f in files {
        let _ = std::fs::write(dir.join(f), "");
    }
    dir
}

#[test]
fn the_first_display_with_neither_a_socket_nor_a_lock_is_picked() {
    let x = folder("desk-x", &["X90", "X91"]);
    let tmp = folder("desk-tmp", &[".X92-lock"]);
    assert_eq!(free_display(&x, &tmp, 0), Some(93));
    // never below the numbers people and remote desktops use
    assert_eq!(free_display(&x, &tmp, 3), Some(93));
    assert_eq!(free_display(&x, &tmp, 120), Some(120));
    assert_eq!(free_display(&x, &tmp, LAST + 1), None);
}

#[test]
fn programs_opened_on_a_desk_go_to_its_display_and_never_to_the_persons_wayland() {
    let env = desk_env(":93", Path::new("/d/xauthority-93"), "unix:path=/tmp/bus");
    let get = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    assert_eq!(get("DISPLAY"), Some(":93"));
    assert_eq!(get("XAUTHORITY"), Some("/d/xauthority-93"));
    assert_eq!(get("DBUS_SESSION_BUS_ADDRESS"), Some("unix:path=/tmp/bus"));
    // an empty value takes the variable away
    assert_eq!(get("WAYLAND_DISPLAY"), Some(""));
    assert_eq!(get("GDK_BACKEND"), Some("x11"));
    assert_eq!(get("QT_QPA_PLATFORM"), Some("xcb"));
}

#[test]
fn a_process_is_on_a_display_only_by_its_exact_variable() {
    let env = b"HOME=/h\0DISPLAY=:93\0PATH=/bin\0".to_vec();
    assert!(on_display(&env, ":93"));
    assert!(!on_display(&env, ":9"));
    assert!(!on_display(b"XDISPLAY=:93\0", ":93"));
}

#[test]
fn dropping_one_desk_only_removes_its_own_subdir() {
    let base = anybot_store::scratch::path("screen-tests", "desk-iso");
    let d1 = desk_dir(&base, 91, 1);
    let d2 = desk_dir(&base, 92, 2);
    std::fs::create_dir_all(&d1).unwrap();
    std::fs::create_dir_all(&d2).unwrap();
    std::fs::write(d1.join("xauthority-91"), b"a").unwrap();
    std::fs::write(d2.join("xauthority-92"), b"b").unwrap();
    assert_ne!(d1, base);
    assert_ne!(d1, d2);
    let procs = Procs {
        display: ":91".to_owned(),
        group: None,
        children: Vec::new(),
        dir: d1.clone(),
    };
    drop(procs);
    // wait for the background cleanup thread (1500ms)
    let removed = (0..30).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        !d1.exists()
    });
    assert!(removed, "dropped desk dir should be removed");
    assert!(
        d2.join("xauthority-92").exists(),
        "sibling desk files must stay intact"
    );
    let _ = std::fs::remove_dir_all(&base);
}

/// Started on this computer's Xvfb (no real desktop is touched): the display answers XTest, a program opened with the
/// desk's variables runs there, and closing the desk ends it.
#[tokio::test]
#[ignore = "starts Xvfb; check-all runs it"]
async fn real_own_desk_starts_runs_a_program_there_and_ends_it() {
    let probe = anybot_tools::needs::Probe::here(true);
    let xvfb = anybot_tools::needs::find_program("own_desktop", &probe)
        .unwrap_or_else(|| panic!("this computer has no Xvfb (the need own_desktop)"));
    let wm = anybot_tools::needs::find_desk_wm(&probe);
    let dir = anybot_store::scratch::path("screen-tests", "real-desk");
    let (procs, name, x, env) = start(&xvfb, wm.as_deref(), &dir, None).unwrap();
    assert!(name.starts_with(':'));
    assert!(crate::shoot::Shoot::shoot(&x).is_ok_and(|f| (f.w, f.h) == (1440, 900)));
    let mut sleeper = Command::new("sleep")
        .arg("30")
        .envs(
            env.iter()
                .filter(|(_, v)| !v.is_empty())
                .map(|(k, v)| (k, v)),
        )
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(200));
    let pid = i32::try_from(sleeper.id()).unwrap();
    assert!(pids_on(&name).contains(&pid));
    drop(procs);
    let ended = (0..40).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        matches!(sleeper.try_wait(), Ok(Some(_)))
    });
    assert!(ended, "the program on the desk was not ended");
    std::thread::sleep(Duration::from_millis(1800));
    assert!(
        !Path::new(crate::locate::X11_DIR)
            .join(format!("X{}", &name[1..]))
            .exists()
    );
}

/// A box as Threads makes its own: a paragraph for each line, a link in one, an emoji drawn as a picture.
const RICH: &str = "<title>Rich</title><div contenteditable role=textbox aria-multiline=true aria-label='Write a reply'>\
<p dir=auto><span>first line</span></p><p dir=auto><span>warm: </span><a href='https://a.test'>https://s.shopee.tw/6AmGasI06z</a><span> nice</span></p>\
<p dir=auto><span>https://s.shopee.tw/W7lvyhJg2</span></p></div>\
<div contenteditable role=textbox aria-label='Empty box'><p><br></p></div>";

/// The browser of this computer with a profile of its own in `profile`, on the desktop of `env`.
fn browser(env: &[(String, String)], profile: &Path) -> Child {
    let probe = anybot_tools::needs::Probe::here(true);
    let exe = anybot_tools::needs::find_program("browser", &probe).unwrap();
    let page: String = RICH.bytes().map(|b| format!("%{b:02X}")).collect();
    let set = env.iter().filter(|(_, v)| !v.is_empty());
    let mut c = Command::new(exe);
    c.arg(format!("--user-data-dir={}", profile.display()))
        .args([
            "--no-first-run",
            "--force-renderer-accessibility",
            "--password-store=basic",
        ])
        .arg(format!("data:text/html,{page}"))
        .envs(set.map(|(k, v)| (k, v)))
        .env_remove("WAYLAND_DISPLAY")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    c.spawn().unwrap()
}

// INV-post-2: what a real browser tells of such a box; before, only a mark for each paragraph was read
#[tokio::test]
#[ignore = "opens a real browser on a desktop of its own (Xvfb)"]
async fn real_a_browsers_reply_box_is_read_to_every_word_of_its_lines() {
    let probe = anybot_tools::needs::Probe::here(true);
    let xvfb = anybot_tools::needs::find_program("own_desktop", &probe).unwrap();
    let dir = anybot_store::scratch::path("screen-tests", "desk-rich");
    // a snap may only write in its own folder
    let snap = std::env::home_dir().map(|h| h.join("snap/chromium/common"));
    let kept = snap.filter(|s| s.is_dir()).unwrap_or_else(|| dir.clone());
    let profile = kept.join(format!("anybot-test-{}", std::process::id()));
    let started = tokio::task::spawn_blocking(move || start(&xvfb, None, &dir, None));
    let (procs, _, _x, env) = started.await.unwrap().unwrap();
    let bus = env.iter().find(|(k, _)| k == "DBUS_SESSION_BUS_ADDRESS");
    let bus = bus.map(|(_, v)| v.as_str());
    crate::atspi::switch_on(bus).await;
    let mut chromium = browser(&env, &profile);
    let tree = crate::atspi::bus(None, bus).await.unwrap();
    let end = Instant::now() + Duration::from_secs(30);
    let (mut told, mut empty) = (String::new(), None);
    while told.is_empty() && Instant::now() < end {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let all = crate::atspi::fields(&tree, chromium.id(), "Rich").await;
        let held = |name: &str| all.iter().find(|f| f.name == name).map(|f| f.value.clone());
        told = held("Write a reply").unwrap_or_default();
        empty = held("Empty box");
    }
    drop(procs);
    let _ = (chromium.kill(), chromium.wait());
    let _ = std::fs::remove_dir_all(&profile);
    let lines: Vec<&str> = told
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let want = [
        "first line",
        "warm: https://s.shopee.tw/6AmGasI06z nice",
        "https://s.shopee.tw/W7lvyhJg2",
    ];
    assert_eq!(lines, want, "{told:?}");
    let empty = empty.expect("the empty box is not told");
    assert_eq!(empty.trim(), "", "a box is not full of its own name");
}
