//! `anybot reset-password --data <dir>` from the command line (FR-set-2):
//! the new password is stored, every device is logged out, and nothing
//! changes on a mistake or while AnyBot is running.

#[cfg(test)]
mod cli {
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output, Stdio};

    use anybot_store::Db;

    const ANYBOT: &str = env!("CARGO_BIN_EXE_anybot");

    fn dir(name: &str) -> PathBuf {
        let d = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/app-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// A data folder with a password and two logged-in devices.
    async fn with_devices(name: &str) -> PathBuf {
        let d = dir(name);
        let db = Db::open(&d).unwrap();
        db.set_password_hash_if_unset("old-hash".into())
            .await
            .unwrap();
        for id in ["a", "b"] {
            let (n, ua, t) = (id.to_owned(), String::new(), format!("token-{id}"));
            db.create_device(id.into(), n, ua, t).await.unwrap();
        }
        d
    }

    fn reset(d: &Path, typed: &str) -> Output {
        let mut child = Command::new(ANYBOT)
            .args(["reset-password", "--data"])
            .arg(d)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(typed.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }

    fn said(o: &Output) -> String {
        format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        )
    }

    // FR-set-2
    #[tokio::test]
    async fn a_new_password_is_set_and_every_device_logged_out() {
        let d = with_devices("reset-ok").await;
        let o = reset(&d, "new-password-1\nnew-password-1\n");
        assert!(o.status.success(), "{}", said(&o));
        assert!(said(&o).contains("2 device(s) logged out"), "{}", said(&o));
        // the password is never echoed back
        assert!(!said(&o).contains("new-password-1"));
        let db = Db::open(&d).unwrap();
        let hash = db.password_hash().await.unwrap().unwrap();
        assert!(hash.starts_with("$argon2"), "{hash}");
        assert!(db.list_devices().await.unwrap().is_empty());
        assert!(db.device_by_token("token-a").await.unwrap().is_none());
        let events = db.read_since(0, 100).await.unwrap();
        assert!(events.iter().any(|e| e.data.kind == "auth.password_reset"));
        assert!(
            events
                .iter()
                .all(|e| !e.data.body.contains("new-password-1"))
        );
    }

    async fn unchanged(d: &Path) {
        let db = Db::open(d).unwrap();
        assert_eq!(
            db.password_hash().await.unwrap().as_deref(),
            Some("old-hash")
        );
        assert_eq!(db.list_devices().await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn a_mistake_changes_nothing() {
        let d = with_devices("reset-bad").await;
        for (typed, why) in [
            ("new-password-1\nnew-password-2\n", "differ"),
            ("short\nshort\n", "at least 8"),
            ("", "no password"),
        ] {
            let o = reset(&d, typed);
            assert!(!o.status.success());
            assert!(said(&o).contains(why), "{}", said(&o));
            unchanged(&d).await;
        }
        let o = reset(&dir("reset-none"), "x\nx\n");
        assert!(!o.status.success() && said(&o).contains("no AnyBot data"));
    }

    #[tokio::test]
    async fn not_while_anybot_is_running() {
        let d = with_devices("reset-running").await;
        // AnyBot holds this lock while it runs
        let lock = std::fs::File::options()
            .create(true)
            .append(true)
            .open(d.join("anybot.lock"))
            .unwrap();
        lock.try_lock().unwrap();
        let o = reset(&d, "new-password-1\nnew-password-1\n");
        assert!(!o.status.success());
        assert!(said(&o).contains("stop it first"), "{}", said(&o));
        drop(lock);
        unchanged(&d).await;
    }
}
