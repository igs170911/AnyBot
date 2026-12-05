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
}
