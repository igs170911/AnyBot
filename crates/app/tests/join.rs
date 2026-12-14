//! `anybot join` with the real binary: a second data folder on this computer is the hand of the first (no second computer, no container).

#[cfg(test)]
mod real {
    use std::io::{BufRead, BufReader, Read};
    use std::net::TcpListener;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};

    use anybot_store::{Db, Target};
    use serde_json::json;

    const ANYBOT: &str = env!("CARGO_BIN_EXE_anybot");

    fn dir(name: &str) -> PathBuf {
        anybot_store::scratch::path("app-tests", name)
    }

    fn free_port() -> u16 {
        TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    }

    /// A data folder with a master key whose settings say to listen on `port` here only.
    async fn host_dir(name: &str, port: u16, code: &str) -> PathBuf {
        let d = dir(name);
        let db = Db::open(&d).unwrap();
        std::fs::write(d.join("master.key"), "ab".repeat(32)).unwrap();
        for (key, value) in [
            ("server.port", json!(port)),
            ("server.bind", json!("127.0.0.1")),
        ] {
            db.set_setting(key, Target::System, value, "test")
                .await
                .unwrap();
        }
        db.open_pair_code(code).await.unwrap();
        d
    }

    fn spawn(args: &[&str], d: &Path) -> (Child, BufReader<std::process::ChildStdout>) {
        let mut child = Command::new(ANYBOT)
            .args(args)
            .arg("--data")
            .arg(d)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        (child, out)
    }

    fn term(child: &Child) {
        let sent = Command::new("kill")
            .args(["-TERM", &child.id().to_string()])
            .status()
            .unwrap();
        assert!(sent.success());
    }

    /// FR-mach-23: what keeps the hand running after a reboot, in the hand's own folder (nothing is installed).
    fn service_files_are_written(hand_d: &Path) {
        #[cfg(target_os = "macos")]
        {
            // the same for a Mac: a signed app that holds the program, and the launchd agent
            let app = hand_d.join("AnyBot Hand.app");
            assert!(app.join("Contents/MacOS/anybot").is_file());
            assert!(app.join("Contents/Info.plist").is_file());
            let agent = std::fs::read_to_string(hand_d.join("com.anybot.hand.plist")).unwrap();
            assert!(agent.contains("<key>KeepAlive</key>"), "{agent}");
            assert!(agent.contains("Contents/MacOS/anybot"), "{agent}");
            let sig = Command::new("/usr/bin/codesign")
                .args(["-dv"])
                .arg(&app)
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&sig.stderr);
            assert!(said.contains("Identifier=com.anybot.hand"), "{said}");
            let req = Command::new("/usr/bin/codesign")
                .args(["-d", "-r-"])
                .arg(&app)
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&req.stdout);
            assert!(
                said.contains("designated => identifier \"com.anybot.hand\""),
                "{said}"
            );
        }
        #[cfg(target_os = "linux")]
        {
            let unit = std::fs::read_to_string(hand_d.join("anybot-hand.service")).unwrap();
            assert!(unit.contains("join --data"), "{unit}");
            assert!(unit.contains("Restart=always"), "{unit}");
        }
    }

    /// An idle hand stays small (NFR-mach-7). The spec's 30 MB is for the release build (measured
    /// 12-06: about 23.5 MB); this is a debug build, whose resident pages are mostly the program
    /// file itself: the dynamic loader reads its whole relocation table (12.5 MB) and writes the
    /// pointer tables it fixes up (6.8 MB), so the total grows with every crate linked in (the
    /// embedding model's tract added about 8 MB, none of it run by a hand; 12-13 on main it was
    /// 65.6 MB, so the total cap is 80 MB). What the hand itself
    /// allocates is checked apart, so a hand that starts loading something big still fails here.
    fn idle_hand_is_small(pid: u32) {
        let ps = Command::new("ps")
            .args(["-o", "rss=", "-p", &pid.to_string()])
            .output()
            .unwrap();
        let rss_kb: u64 = String::from_utf8_lossy(&ps.stdout).trim().parse().unwrap();
        assert!(rss_kb < 80 * 1024, "{rss_kb} kB");
        #[cfg(target_os = "linux")]
        {
            // the hand's own memory: heap, stacks and the fixed-up tables, not the program's pages
            let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap();
            let anon_kb: u64 = status
                .lines()
                .find_map(|l| l.strip_prefix("RssAnon:"))
                .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
                .unwrap();
            assert!(anon_kb < 16 * 1024, "{anon_kb} kB of its own");
        }
    }

    // FR-mach-4, FR-mach-5, FR-mach-6, FR-mach-7, NFR-mach-2, NFR-mach-7
    #[tokio::test]
    async fn the_same_binary_joins_a_host_and_shows_up_online() {
        let port = free_port();
        let host_d = host_dir("join-host", port, "123456").await;
        let (mut host, mut host_out) = spawn(&[], &host_d);
        let mut banner = String::new();
        host_out.read_line(&mut banner).unwrap();
        let addr = format!("127.0.0.1:{}", banner.trim().rsplit(':').next().unwrap());

        let hand_d = dir("join-hand");
        std::fs::create_dir_all(&hand_d).unwrap();
        std::fs::write(hand_d.join("master.key"), "cd".repeat(32)).unwrap();
        let pasted = Instant::now();
        let (mut hand, mut hand_out) = spawn(&["join", &addr, "123456"], &hand_d);
        let mut line = String::new();
        hand_out.read_line(&mut line).unwrap();
        assert!(line.starts_with("paired with"), "{line}");
        assert!(hand_d.join("hand.json").is_file());
        // FR-mach-23: a unit file for systemd, in the hand's own folder (nothing is installed)
        service_files_are_written(&hand_d);

        // the host lists it and has heard from it
        let db = Db::open(&host_d).unwrap();
        let started = Instant::now();
        let seen = loop {
            let all = db.list_machines().await.unwrap();
            let hand_row = all.into_iter().find(|m| !m.is_host);
            if let Some(m) = hand_row.filter(|m| m.last_seen_ms.is_some()) {
                break m;
            }
            assert!(started.elapsed() < Duration::from_secs(5), "never online");
            tokio::time::sleep(Duration::from_millis(100)).await;
        };
        // NFR-mach-2: from pasting the command to the host listing it online
        assert!(
            pasted.elapsed() < Duration::from_secs(5),
            "{:?}",
            pasted.elapsed()
        );
        idle_hand_is_small(hand.id());
        assert!(!seen.caps_json.is_empty() && seen.caps_json != "{}");
        assert!(!seen.fingerprint.is_empty());

        // a code works once: a second computer with the same code is refused
        let other_d = dir("join-other");
        std::fs::create_dir_all(&other_d).unwrap();
        std::fs::write(other_d.join("master.key"), "ef".repeat(32)).unwrap();
        let again = Command::new(ANYBOT)
            .args(["join", &addr, "123456", "--data"])
            .arg(&other_d)
            .output()
            .unwrap();
        assert!(!again.status.success());
        assert!(String::from_utf8_lossy(&again.stderr).contains("pairing code"));

        term(&hand);
        let mut rest = String::new();
        hand_out.read_to_string(&mut rest).unwrap();
        assert!(hand.wait().unwrap().success());
        term(&host);
        host.wait().unwrap();
    }

    // FR-mach-23: the native installer pairs once, then starts only with the saved folder.
    #[tokio::test]
    async fn native_service_resumes_twice_without_the_code() {
        let host_dir = host_dir("service-host", free_port(), "183442").await;
        let (mut host, mut out) = spawn(&[], &host_dir);
        let mut banner = String::new();
        out.read_line(&mut banner).unwrap();
        let addr = format!("127.0.0.1:{}", banner.trim().rsplit(':').next().unwrap());
        let hand_dir = dir("service-hand");
        std::fs::create_dir_all(&hand_dir).unwrap();
        std::fs::write(hand_dir.join("master.key"), "cd".repeat(32)).unwrap();
        let pair = Command::new(ANYBOT)
            .args(["__anybot_pair", &addr, "183442"])
            .arg(&hand_dir)
            .output()
            .unwrap();
        let db = Db::open(&host_dir).unwrap();
        let mut seen = None;
        let mut resumes = 0;
        for _ in 0..2 {
            let (mut hand, _out) = spawn(&["join"], &hand_dir);
            let start = Instant::now();
            let mut next = seen;
            while next == seen && start.elapsed() < Duration::from_secs(8) {
                tokio::time::sleep(Duration::from_millis(100)).await;
                next = db
                    .list_machines()
                    .await
                    .unwrap()
                    .into_iter()
                    .find(|m| !m.is_host)
                    .and_then(|m| m.last_seen_ms);
            }
            if hand.try_wait().unwrap().is_none() {
                term(&hand);
            }
            hand.wait().unwrap();
            if next <= seen {
                break;
            }
            seen = next;
            resumes += 1;
        }
        term(&host);
        host.wait().unwrap();
        assert!(
            pair.status.success(),
            "{}",
            String::from_utf8_lossy(&pair.stderr)
        );
        assert_eq!(resumes, 2);
        assert!(!host_dir.join("hand.json").exists());
    }

    #[test]
    fn an_unreachable_host_says_so() {
        let d = dir("join-unreachable");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("master.key"), "ab".repeat(32)).unwrap();
        // port 1 never has a listener; a borrowed free port could be taken by
        // the other test's host (same code) and this test would then pair
        let out = Command::new(ANYBOT)
            .args(["join", "127.0.0.1:1", "123456", "--data"])
            .arg(&d)
            .output()
            .unwrap();
        assert!(!out.status.success());
        // An unreachable host must not trigger screen driver provisioning.
        assert!(!d.join("tools").exists(), "driver download before pairing");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains("cannot reach") && err.contains("firewall"),
            "{err}"
        );
    }
}
