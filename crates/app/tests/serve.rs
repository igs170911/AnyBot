//! The real `anybot` binary: it serves on the port in its settings, ends
//! cleanly on a stop signal, refuses a second run on the same folder, and
//! reports a bad command line or a missing data folder.

#[cfg(test)]
mod real {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, ExitStatus, Output, Stdio};

    use anybot_store::{Db, Target};
    use serde_json::json;

    const ANYBOT: &str = env!("CARGO_BIN_EXE_anybot");

    fn dir(name: &str) -> PathBuf {
        let d = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/app-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn free_port() -> u16 {
        TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    }

    /// A data folder with a master key (never the real keyring) whose
    /// settings say to listen on `port` at this machine only.
    async fn prepared(name: &str, port: u16) -> PathBuf {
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
        d
    }

    struct Running {
        child: Child,
        out: BufReader<std::process::ChildStdout>,
        banner: String,
    }

    fn start(d: &Path) -> Running {
        let mut child = Command::new(ANYBOT)
            .arg("--data")
            .arg(d)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut banner = String::new();
        out.read_line(&mut banner).unwrap();
        Running { child, out, banner }
    }

    impl Running {
        fn port(&self) -> u16 {
            let url = self.banner.rsplit("http://127.0.0.1:").next().unwrap();
            url.trim().parse().unwrap()
        }

        fn get(&self, path: &str) -> String {
            let mut s = TcpStream::connect(("127.0.0.1", self.port())).unwrap();
            write!(
                s,
                "GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            let mut text = String::new();
            s.read_to_string(&mut text).unwrap();
            text
        }

        /// Send `signal` (`TERM` or `INT`) and wait for the process to end by itself.
        fn stop(mut self, signal: &str) -> (ExitStatus, String) {
            // An answer proves the server loop (and with it the signal
            // handlers) is up; the banner is printed a little earlier.
            assert!(self.get("/api/auth/state").starts_with("HTTP/1.1 200"));
            let pid = self.child.id().to_string();
            let sent = Command::new("kill")
                .args([format!("-{signal}"), pid])
                .status()
                .unwrap();
            assert!(sent.success());
            let mut rest = String::new();
            self.out.read_to_string(&mut rest).unwrap();
            (self.child.wait().unwrap(), rest)
        }
    }

    // FR-mach-1
    #[tokio::test]
    async fn it_serves_on_the_configured_port_and_ends_cleanly_on_sigterm() {
        let d = prepared("serve-term", free_port()).await;
        let run = start(&d);
        assert!(run.banner.contains("data dir:"), "{}", run.banner);
        let reply = run.get("/api/auth/state");
        assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
        assert!(reply.contains("\"password_set\""), "{reply}");
        let (status, rest) = run.stop("TERM");
        assert!(status.success(), "{status:?}");
        assert!(rest.contains("stop signal received"), "{rest}");
    }

    #[tokio::test]
    async fn a_stop_sent_right_after_the_banner_still_ends_cleanly() {
        let d = prepared("serve-early-term", free_port()).await;
        let mut run = start(&d);
        let pid = run.child.id().to_string();
        let sent = Command::new("kill").args(["-TERM", &pid]).status().unwrap();
        assert!(sent.success());
        let mut rest = String::new();
        run.out.read_to_string(&mut rest).unwrap();
        let status = run.child.wait().unwrap();
        assert!(status.success(), "{status:?}");
        assert!(rest.contains("stop signal received"), "{rest}");
    }

    #[tokio::test]
    async fn it_also_ends_cleanly_on_sigint() {
        let d = prepared("serve-int", free_port()).await;
        let run = start(&d);
        let (status, rest) = run.stop("INT");
        assert!(status.success(), "{status:?}");
        assert!(rest.contains("shutting down"), "{rest}");
    }

    #[tokio::test]
    async fn a_taken_port_moves_to_the_next_one_and_says_so() {
        let busy = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = busy.local_addr().unwrap().port();
        let d = prepared("serve-taken", port).await;
        let run = start(&d);
        assert_ne!(run.port(), port, "{}", run.banner);
        let (status, _) = run.stop("TERM");
        assert!(status.success());
        drop(busy);
    }

    #[tokio::test]
    async fn a_second_run_on_the_same_folder_is_refused_while_the_first_runs() {
        let d = prepared("serve-twice", free_port()).await;
        let first = start(&d);
        let second = Command::new(ANYBOT).arg("--data").arg(&d).output().unwrap();
        assert!(!second.status.success());
        let err = String::from_utf8_lossy(&second.stderr);
        assert!(err.contains("another AnyBot"), "{err}");
        let (status, _) = first.stop("TERM");
        assert!(status.success());
    }

    fn run_args(args: &[&str], data_home: Option<&Path>) -> Output {
        let mut c = Command::new(ANYBOT);
        c.args(args);
        if let Some(h) = data_home {
            // Linux reads XDG_DATA_HOME, macOS the home folder
            c.env("XDG_DATA_HOME", h).env("HOME", h);
        }
        c.output().unwrap()
    }

    #[test]
    fn a_bad_command_line_prints_the_usage_and_fails() {
        let o = run_args(&["--nope"], None);
        assert!(!o.status.success());
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains("unknown argument: --nope"), "{err}");
        assert!(err.contains("usage:"), "{err}");
    }

    #[test]
    fn join_needs_both_a_host_and_a_code_or_a_folder_that_paired() {
        let o = run_args(&["join", "onlyhost"], None);
        assert!(!o.status.success());
        assert!(String::from_utf8_lossy(&o.stderr).contains("both or neither"));
        let home = dir("serve-join-home");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("master.key"), "ab".repeat(32)).unwrap();
        let o = run_args(&["join", "--data", home.to_str().unwrap()], None);
        assert!(!o.status.success());
        assert!(String::from_utf8_lossy(&o.stderr).contains("has not paired"));
    }

    // FR-set-2
    #[test]
    fn without_data_the_default_folder_is_under_the_users_data_home() {
        let home = dir("serve-home");
        let o = run_args(&["reset-password"], Some(&home));
        assert!(!o.status.success());
        let err = String::from_utf8_lossy(&o.stderr);
        let folder = if cfg!(target_os = "macos") {
            home.join("Library/Application Support/anybot")
        } else {
            home.join("anybot")
        };
        let want = format!("no AnyBot data in {}", folder.display());
        assert!(err.contains(&want), "{err}");
    }

    #[tokio::test]
    async fn a_database_that_cannot_be_opened_is_reported() {
        let d = dir("serve-baddb");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("anybot.db"), "this is not a database").unwrap();
        let o = run_args(&["--data", d.to_str().unwrap()], None);
        assert!(!o.status.success());
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains("cannot open the database"), "{err}");
    }

    #[test]
    fn a_data_path_that_is_a_file_is_reported() {
        let d = dir("serve-file");
        std::fs::write(&d, "x").unwrap();
        let o = run_args(&["--data", d.to_str().unwrap()], None);
        assert!(!o.status.success());
        assert!(String::from_utf8_lossy(&o.stderr).contains("cannot create folder"));
    }
}
