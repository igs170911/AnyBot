//! 「重新啟動」 on the real binary (FR-set-18): after a new port is saved and a
//! restart asked for, the same process serves on the new port.

#[cfg(test)]
mod real {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::process::{Command, Stdio};

    use anybot_store::{Db, Target};
    use serde_json::json;

    const ANYBOT: &str = env!("CARGO_BIN_EXE_anybot");

    fn free_port() -> u16 {
        TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    }

    /// One request on `port`: the whole answer, head and body.
    fn send(port: u16, method: &str, path: &str, cookie: &str, body: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(
            s,
            "{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\
             Content-Type: application/json\r\nCookie: {cookie}\r\n\
             Content-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut text = String::new();
        s.read_to_string(&mut text).unwrap();
        text
    }

    fn banner_port(line: &str) -> u16 {
        line.rsplit("http://127.0.0.1:")
            .next()
            .unwrap()
            .trim()
            .parse()
            .unwrap()
    }

    // FR-set-18
    #[tokio::test]
    async fn a_restart_comes_back_on_the_new_port_in_the_same_process() {
        let d = anybot_store::scratch::path("app-tests", "restart-port");
        let first = free_port();
        {
            let db = Db::open(&d).unwrap();
            std::fs::write(d.join("master.key"), "ab".repeat(32)).unwrap();
            for (key, value) in [
                ("server.port", json!(first)),
                ("server.bind", json!("127.0.0.1")),
            ] {
                db.set_setting(key, Target::System, value, "test")
                    .await
                    .unwrap();
            }
        }
        let mut child = Command::new(ANYBOT)
            .arg("--data")
            .arg(&d)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        assert_eq!(banner_port(&line), first, "{line}");

        let r = send(
            first,
            "POST",
            "/api/auth/setup",
            "",
            r#"{"password":"longenough"}"#,
        );
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");
        let cookie = r
            .lines()
            .find_map(|l| l.strip_prefix("set-cookie: "))
            .and_then(|c| c.split(';').next())
            .unwrap()
            .to_owned();
        let second = free_port();
        let r = send(
            first,
            "PUT",
            "/api/settings/server.port",
            &cookie,
            &format!(r#"{{"value":{second}}}"#),
        );
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");
        let r = send(first, "POST", "/api/system/restart", &cookie, "{}");
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");

        // the same process prints a new banner with the new port
        let mut seen = String::new();
        let port = loop {
            line.clear();
            assert!(out.read_line(&mut line).unwrap() > 0, "ended early: {seen}");
            seen.push_str(&line);
            if line.contains("data dir:") {
                break banner_port(&line);
            }
        };
        assert_eq!(port, second, "{seen}");
        let r = send(second, "GET", "/api/system/runtime", &cookie, "");
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");
        assert!(r.contains(&format!("\"port\":{second}")), "{r}");
        assert!(TcpStream::connect(("127.0.0.1", first)).is_err());

        let pid = child.id().to_string();
        assert!(
            Command::new("kill")
                .args(["-TERM", &pid])
                .status()
                .unwrap()
                .success()
        );
        let mut rest = String::new();
        out.read_to_string(&mut rest).unwrap();
        assert!(child.wait().unwrap().success(), "{rest}");
    }

    // FR-set-18, NFR-files-5: started in the standard folder it ends what a crash left; a restart whose program is gone says so
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_restart_whose_program_is_gone_says_so_and_ends() {
        use std::os::unix::process::CommandExt;
        let home = anybot_store::scratch::dir("app-tests", "restart-gone");
        let port = free_port();
        let mut left = Command::new("sleep")
            .arg("1000")
            .process_group(0)
            .spawn()
            .unwrap();
        {
            let db = Db::open(&home.join("anybot")).unwrap();
            std::fs::write(home.join("anybot/master.key"), "ab".repeat(32)).unwrap();
            for (key, value) in [
                ("server.port", json!(port)),
                ("server.bind", json!("127.0.0.1")),
            ] {
                db.set_setting(key, Target::System, value, "test")
                    .await
                    .unwrap();
            }
            let stat = std::fs::read_to_string(format!("/proc/{}/stat", left.id())).unwrap();
            let mark = stat.rsplit_once(')').unwrap().1.split_whitespace().nth(19);
            db.command_started(i64::from(left.id()), mark.unwrap().to_owned(), 1)
                .await
                .unwrap();
        }
        let exe = home.join("anybot-copy");
        std::fs::copy(ANYBOT, &exe).unwrap();
        let mut child = Command::new(&exe)
            .env("XDG_DATA_HOME", &home)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        assert_eq!(banner_port(&line), port, "{line}");
        assert!(!left.wait().unwrap().success(), "left by the crash, ended");
        let r = send(
            port,
            "POST",
            "/api/auth/setup",
            "",
            r#"{"password":"longenough"}"#,
        );
        let cookie = r
            .lines()
            .find_map(|l| l.strip_prefix("set-cookie: "))
            .and_then(|c| c.split(';').next())
            .unwrap()
            .to_owned();
        std::fs::remove_file(&exe).unwrap();
        let r = send(port, "POST", "/api/system/restart", &cookie, "{}");
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");
        assert!(!child.wait().unwrap().success());
        let mut said = String::new();
        child
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut said)
            .unwrap();
        assert!(said.contains("ended 1 command(s)"), "{said}");
        assert!(said.contains("cannot start again"), "{said}");
    }

    // FR-set-26
    #[test]
    fn an_update_that_cannot_start_puts_the_program_before_back_and_starts_it() {
        let home = anybot_store::scratch::path("app-tests", "update-back");
        let (data, exe) = (home.join("data"), home.join("anybot-copy"));
        let updates = data.join(anybot_update::DIR);
        std::fs::create_dir_all(&updates).unwrap();
        // the one before cannot be run either, so this process stays to tell
        let before = "#!/no/such/program\n";
        std::fs::write(&exe, before).unwrap();
        let new = home.join("new");
        std::fs::copy(ANYBOT, &new).unwrap();
        anybot_update::replace_exe(&exe, &new, &updates).unwrap();
        let pending = anybot_update::Pending {
            from: "0.0.1".into(),
            to: anybot_update::CURRENT.into(),
            backup: None,
        };
        anybot_update::write_pending(&updates, &pending).unwrap();
        std::fs::write(data.join("anybot.db"), "not a database, only a text").unwrap();
        let o = Command::new(&exe)
            .arg("--data")
            .arg(&data)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&o.stderr).into_owned();
        assert!(!o.status.success());
        assert!(said.contains("cannot open the database"), "{said}");
        assert!(said.contains("going back to the version before"), "{said}");
        assert_eq!(std::fs::read(&exe).unwrap(), before.as_bytes());
        assert!(anybot_update::read_pending(&updates).is_none());
    }
}
