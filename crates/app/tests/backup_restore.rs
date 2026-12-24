//! A backup and restore with the real `anybot`: on the same computer the
//! process restarts itself (same process id) and what changed since is gone;
//! on another computer (another folder, another master key) the backup goes
//! back in with the first one's recovery key and its secrets open.

#[cfg(test)]
mod real {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::path::{Path, PathBuf};
    use std::process::{Child, ChildStdout, Command, Stdio};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use anybot_store::{Db, FileSource, NewBot, Target, Vault};
    use serde_json::{Value, json};

    const ANYBOT: &str = env!("CARGO_BIN_EXE_anybot");
    const PASSWORD: &str = "longenough";
    const CANARY: &str = "sk-canary-restore-0123456789";

    fn free_port() -> u16 {
        TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    }

    /// A data folder with its own master key, listening on `port` here only.
    async fn prepared(name: &str, port: u16, key: &str) -> PathBuf {
        let d = anybot_store::scratch::path("app-tests", name);
        let db = Db::open(&d).unwrap();
        std::fs::write(d.join("master.key"), key.repeat(32)).unwrap();
        for (k, v) in [
            ("server.port", json!(port)),
            ("server.bind", json!("127.0.0.1")),
        ] {
            db.set_setting(k, Target::System, v, "test").await.unwrap();
        }
        d
    }

    fn vault(d: &Path) -> Vault {
        Vault::new(Arc::new(FileSource::new(d)))
    }

    struct Server {
        child: Child,
        out: BufReader<ChildStdout>,
        port: u16,
        cookie: String,
    }

    struct Reply {
        status: u16,
        body: Vec<u8>,
        cookie: Option<String>,
    }

    impl Reply {
        fn json(&self) -> Value {
            serde_json::from_slice(&self.body).unwrap_or(Value::Null)
        }
    }

    fn start(d: &Path, port: u16) -> Server {
        let mut child = Command::new(ANYBOT)
            .arg("--data")
            .arg(d)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        let mut banner = String::new();
        out.read_line(&mut banner).unwrap();
        assert!(banner.contains(&port.to_string()), "{banner}");
        Server {
            child,
            out,
            port,
            cookie: String::new(),
        }
    }

    impl Server {
        fn send(&self, method: &str, path: &str, kind: &str, body: &[u8]) -> Reply {
            let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
            let head = format!(
                "{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\nCookie: {}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n",
                self.cookie,
                body.len()
            );
            s.write_all(head.as_bytes()).unwrap();
            s.write_all(body).unwrap();
            let mut raw = Vec::new();
            s.read_to_end(&mut raw).unwrap();
            let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
            let head = String::from_utf8_lossy(&raw[..split]).into_owned();
            let status = head[9..12].parse().unwrap();
            let cookie = head
                .lines()
                .find_map(|l| l.strip_prefix("set-cookie: "))
                .and_then(|c| c.split(';').next())
                .map(str::to_owned);
            let mut body = raw[split + 4..].to_vec();
            if head.to_lowercase().contains("transfer-encoding: chunked") {
                body = unchunk(&body);
            }
            Reply {
                status,
                body,
                cookie,
            }
        }

        fn post(&self, path: &str, body: &Value) -> Reply {
            self.send(
                "POST",
                path,
                "application/json",
                body.to_string().as_bytes(),
            )
        }

        fn get(&self, path: &str) -> Reply {
            self.send("GET", path, "application/json", b"")
        }

        fn sign_in(&mut self, path: &str) {
            let r = self.post(path, &json!({ "password": PASSWORD }));
            assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
            self.cookie = r.cookie.unwrap();
        }

        /// After a restore was accepted: the same process says it restarts and
        /// serves again.
        fn comes_back(&mut self) {
            let pid = self.child.id();
            let mut seen = String::new();
            while !seen.contains("data dir:") {
                let mut line = String::new();
                assert!(self.out.read_line(&mut line).unwrap() > 0, "{seen}");
                seen.push_str(&line);
            }
            assert!(seen.contains("restarting"), "{seen}");
            assert!(self.child.try_wait().unwrap().is_none());
            assert_eq!(self.child.id(), pid);
            let until = Instant::now() + Duration::from_secs(20);
            while TcpStream::connect(("127.0.0.1", self.port)).is_err() {
                assert!(Instant::now() < until, "did not come back: {seen}");
                std::thread::sleep(Duration::from_millis(50));
            }
        }

        fn stop(mut self) {
            let pid = self.child.id().to_string();
            Command::new("kill").args(["-TERM", &pid]).status().unwrap();
            let mut rest = String::new();
            let _ = self.out.read_to_string(&mut rest);
            assert!(self.child.wait().unwrap().success());
        }
    }

    impl Drop for Server {
        // a failed test leaves no server behind
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    fn unchunk(mut b: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        loop {
            let end = b.windows(2).position(|w| w == b"\r\n").unwrap();
            let n =
                usize::from_str_radix(std::str::from_utf8(&b[..end]).unwrap().trim(), 16).unwrap();
            if n == 0 {
                return out;
            }
            out.extend_from_slice(&b[end + 2..end + 2 + n]);
            b = &b[end + 2 + n + 2..];
        }
    }

    async fn add_bot(d: &Path, name: &str) {
        let db = Db::open(d).unwrap();
        db.create_bot(NewBot {
            name: name.into(),
            description: String::new(),
            instructions: String::new(),
            face: anybot_core::face_from_name(name),
            pinned: false,
            sort: None,
            group_id: None,
        })
        .await
        .unwrap();
    }

    // FR-set-23, FR-set-24, NFR-set-5
    #[tokio::test(flavor = "multi_thread")]
    async fn back_up_restore_here_and_on_another_computer() {
        let port_a = free_port();
        let a = prepared("restore-a", port_a, "ab").await;
        let (secret, words) = {
            let db = Db::open(&a).unwrap();
            let v = vault(&a);
            (
                v.put(&db, "service", CANARY).await.unwrap(),
                v.recovery_words(&db).await.unwrap(),
            )
        };
        add_bot(&a, "搬家助理").await;
        let mut s = start(&a, port_a);
        s.sign_in("/api/auth/setup");
        let made = s.post("/api/backups", &json!({}));
        assert_eq!(made.status, 202);
        let mut list = s.get("/api/backups").json();
        while list["running"] == true {
            std::thread::sleep(std::time::Duration::from_millis(50));
            list = s.get("/api/backups").json();
        }
        let name = list["last"]["detail"]["name"].as_str().unwrap().to_owned();
        let r = s.send(
            "PUT",
            "/api/settings/backup.time",
            "application/json",
            br#"{"value":"05:30"}"#,
        );
        assert_eq!(r.status, 200);
        // on this computer: no key asked, the restart puts the old value back
        let r = s.post("/api/backups/restore", &json!({ "name": name }));
        assert_eq!(r.status, 202, "{}", String::from_utf8_lossy(&r.body));
        s.comes_back();
        let r = s.get("/api/settings/backup.time");
        assert_eq!(
            r.json()["value"],
            "04:00",
            "{}",
            String::from_utf8_lossy(&r.body)
        );
        let file = s.get(&format!("/api/backups/file/{name}"));
        assert_eq!(file.status, 200);
        s.stop();

        // another computer: its own key and secret; the first one's words open the backup
        let port_b = free_port();
        let b = prepared("restore-b", port_b, "cd").await;
        {
            let db = Db::open(&b).unwrap();
            vault(&b).put(&db, "own", "other").await.unwrap();
        }
        let mut s = start(&b, port_b);
        s.sign_in("/api/auth/setup");
        let up = s.send(
            "POST",
            "/api/backups/upload",
            "application/octet-stream",
            &file.body,
        );
        assert_eq!(up.status, 200, "{}", String::from_utf8_lossy(&up.body));
        let r = s.post("/api/backups/restore", &json!({ "name": "upload" }));
        assert_eq!(r.status, 409);
        let r = s.post(
            "/api/backups/restore",
            &json!({ "name": "upload", "words": words }),
        );
        assert_eq!(r.status, 202, "{}", String::from_utf8_lossy(&r.body));
        // the restored settings are the first computer's, but this computer
        // keeps its own port, so the address does not change
        s.comes_back();
        assert_ne!(port_a, port_b);
        // the first computer's password and data now
        s.sign_in("/api/auth/login");
        let bots = s.get("/api/bots");
        assert!(String::from_utf8_lossy(&bots.body).contains("搬家助理"));
        let r = s.get("/api/settings/backup.time");
        assert_eq!(r.json()["value"], "04:00");
        s.stop();
        let db = Db::open(&b).unwrap();
        let got = vault(&b).reveal_for_request(&db, secret).await.unwrap();
        assert_eq!(got.as_deref(), Some(CANARY));
    }
}
