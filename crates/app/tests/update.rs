//! An update on the real binary (FR-set-26): a copy of the program in a
//! scratch folder is told to update from a local fake release server; it
//! backs up, puts the new program in place and comes back as it, in the same
//! process. (The user's own program and data folder are never touched.)

#[cfg(test)]
mod real {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::path::Path;
    use std::process::{Command, Stdio};

    use anybot_store::{Db, Target};
    use anybot_update::test_support::FakeServer;
    use serde_json::json;

    const ANYBOT: &str = env!("CARGO_BIN_EXE_anybot");

    fn free_port() -> u16 {
        TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    }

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

    fn runnable(p: &Path) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A data folder that listens on `port` of 127.0.0.1, with a master key file.
    async fn prepare(data: &Path, port: u16) {
        let db = Db::open(data).unwrap();
        std::fs::write(data.join("master.key"), "ab".repeat(32)).unwrap();
        for (key, value) in [
            ("server.port", json!(port)),
            ("server.bind", json!("127.0.0.1")),
        ] {
            db.set_setting(key, Target::System, value, "test")
                .await
                .unwrap();
        }
    }

    /// Set the password; the session cookie.
    fn sign_in(port: u16) -> String {
        let r = send(
            port,
            "POST",
            "/api/auth/setup",
            "",
            r#"{"password":"longenough"}"#,
        );
        r.lines()
            .find_map(|l| l.strip_prefix("set-cookie: "))
            .and_then(|c| c.split(';').next())
            .unwrap()
            .to_owned()
    }

    // FR-set-26
    #[tokio::test(flavor = "multi_thread")]
    async fn an_update_backs_up_replaces_the_program_and_comes_back_as_it() {
        let d = anybot_store::scratch::dir("app-tests", "update");
        let data = d.join("data");
        let port = free_port();
        prepare(&data, port).await;
        // the program that runs: a copy; the release: a program that says 9.9.9
        // and then runs the same copy (no second build of AnyBot is needed)
        let bin = d.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("anybot");
        let real = bin.join("real-anybot");
        std::fs::copy(ANYBOT, &exe).unwrap();
        std::fs::copy(ANYBOT, &real).unwrap();
        let release = format!(
            "#!/bin/sh\n[ \"$1\" = __anybot_version ] && echo 9.9.9 && exit 0\nexec \"{}\" \"$@\"\n",
            real.display()
        );
        let srv = FakeServer::start().await.unwrap();
        let (os, arch) = anybot_update::platform();
        srv.publish("9.9.9", &[(os, arch, release.as_bytes())]);
        runnable(&exe);

        let mut child = Command::new(&exe)
            .arg("--data")
            .arg(&data)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        assert!(line.contains("data dir:"), "{line}");
        let cookie = sign_in(port);
        let body = format!(r#"{{"value":"{}"}}"#, srv.base);
        let r = send(port, "PUT", "/api/settings/update.source", &cookie, &body);
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");
        let r = send(port, "POST", "/api/system/update/install", &cookie, "{}");
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");

        // the same process comes back, now started from the new program
        let mut seen = String::new();
        loop {
            line.clear();
            assert!(out.read_line(&mut line).unwrap() > 0, "ended early: {seen}");
            seen.push_str(&line);
            if line.contains("data dir:") {
                break;
            }
        }
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), release);
        let r = send(port, "GET", "/api/system/update", &cookie, "");
        assert!(r.contains("\"kind\":\"update.done\""), "{r}");
        assert!(r.contains("\"to\":\"9.9.9\""), "{r}");
        let backups = std::fs::read_dir(data.join("backups")).unwrap().count();
        assert!(backups >= 1);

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
}
