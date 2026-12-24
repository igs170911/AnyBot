//! What the real binary answers on its command line without a server: its version, a call it cannot take, and the
//! data folder it uses when none is named. (`XDG_DATA_HOME` points at a scratch folder; the user's own is not touched.)

#[cfg(test)]
mod real {
    use std::path::Path;
    use std::process::{Command, Output};

    fn anybot(args: &[&str], home: Option<&Path>) -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_anybot"));
        cmd.args(args);
        if let Some(h) = home {
            cmd.env("XDG_DATA_HOME", h);
        }
        cmd.output().unwrap()
    }

    fn err(o: &Output) -> String {
        String::from_utf8_lossy(&o.stderr).into_owned()
    }

    // FR-set-26: a downloaded update is tried with this before it takes over
    #[test]
    fn a_program_tried_before_an_update_says_its_version() {
        let o = anybot(&["__anybot_version"], None);
        assert!(o.status.success());
        assert_eq!(
            String::from_utf8_lossy(&o.stdout).trim(),
            env!("CARGO_PKG_VERSION")
        );
    }

    #[test]
    fn a_line_it_cannot_take_ends_with_how_to_use_it() {
        let o = anybot(&["--port", "80"], None);
        assert!(!o.status.success());
        assert!(err(&o).contains("unknown argument: --port"), "{}", err(&o));
        assert!(err(&o).contains("anybot reset-password"), "{}", err(&o));
        // the installer's pairing call with a word missing
        let o = anybot(&["__anybot_pair", "10.0.0.1"], None);
        assert!(!o.status.success());
        assert!(err(&o).contains("anybot join <host> <code>"), "{}", err(&o));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn without_data_named_the_standard_folder_is_used() {
        let home = anybot_store::scratch::dir("app-tests", "standard-folder");
        let own = home.join("anybot");
        let o = anybot(&["reset-password"], Some(&home));
        assert!(!o.status.success());
        assert!(
            err(&o).contains(&format!("no AnyBot data in {}", own.display())),
            "{}",
            err(&o)
        );
        // a hand that never paired has no host to work for
        let o = anybot(&["join"], Some(&home));
        assert!(!o.status.success(), "{}", err(&o));
        assert!(own.join("anybot.lock").is_file());
    }

    // FR-set-1: a start that cannot work ends with the reason, not with a server that is half there
    #[tokio::test]
    async fn a_start_that_cannot_work_says_why() {
        use anybot_store::{Db, Target};
        let said = |args: &[&str]| {
            let o = anybot(args, None);
            assert!(!o.status.success());
            err(&o)
        };
        let home = anybot_store::scratch::dir("app-tests", "cannot-start");
        assert!(said(&["--data", ""]).contains("cannot use the folder"));
        assert!(said(&["join", "--data", ""]).contains("cannot use the folder"));
        assert!(said(&["__anybot_pair", "h", "1", ""]).contains("empty"));

        let file = home.join("file");
        std::fs::write(&file, "x").unwrap();
        let file = file.to_string_lossy().into_owned();
        assert!(said(&["--data", &file]).contains("cannot create folder"));

        // a lock that cannot be opened, and a database that is none
        let bad = home.join("bad");
        std::fs::create_dir_all(bad.join("anybot.lock")).unwrap();
        let at = bad.to_string_lossy().into_owned();
        assert!(said(&["--data", &at]).contains("cannot open"));
        std::fs::remove_dir(bad.join("anybot.lock")).unwrap();
        std::fs::write(
            bad.join("anybot.db"),
            "this is not a database, it is a text",
        )
        .unwrap();
        for args in [&["--data", &at][..], &["reset-password", "--data", &at]] {
            assert!(said(args).contains("cannot open the database"), "{args:?}");
        }

        // every port it may take is taken
        let (port, _taken) = (20_000u16..60_000)
            .step_by(50)
            .find_map(|p| {
                let all: Result<Vec<_>, _> = (p..=p + anybot_server::FALLBACK_PORTS)
                    .map(|p| std::net::TcpListener::bind(("127.0.0.1", p)))
                    .collect();
                all.ok().map(|l| (p, l))
            })
            .unwrap();
        let busy = home.join("busy");
        let db = Db::open(&busy).unwrap();
        std::fs::write(busy.join("master.key"), "ab".repeat(32)).unwrap();
        for (key, value) in [
            ("server.port", serde_json::json!(port)),
            ("server.bind", serde_json::json!("127.0.0.1")),
        ] {
            db.set_setting(key, Target::System, value, "test")
                .await
                .unwrap();
        }
        drop(db);
        let why = said(&["--data", &busy.to_string_lossy()]);
        assert!(
            why.contains(&format!("cannot listen on 127.0.0.1:{port}")),
            "{why}"
        );
    }

    // NFR-files-8: a sandbox that cannot be read is no sandbox: the command is not run without it
    #[test]
    fn a_command_whose_sandbox_cannot_be_read_is_not_run() {
        let o = anybot(&["__anybot_sandbox", "nonsense"], None);
        assert_eq!(o.status.code(), Some(126), "{}", err(&o));
    }
}
