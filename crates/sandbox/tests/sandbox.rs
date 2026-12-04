//! The real thing: commands started through the launcher with Landlock on this
//! machine. Only sandboxed child processes are started; the test process itself
//! is never restricted, and every file is under `target/`.

#[cfg(test)]
mod real {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};
    use std::sync::Arc;
    use std::time::Instant;

    use anybot_core::SandboxRules;
    use anybot_sandbox::{Engine, Jail};
    use anybot_tools::{Closed, Hide, Sandbox, SandboxCall};

    const LAUNCHER: &str = env!("CARGO_BIN_EXE_anybot_sandbox_launch");

    struct Fixed(SandboxRules);

    impl Closed for Fixed {
        fn closed(&self, _: i64) -> SandboxRules {
            self.0.clone()
        }
        fn names(&self, _: i64) -> Vec<(String, String)> {
            Vec::new()
        }
    }

    /// A fake home with a work folder, secrets and data.
    fn home(name: &str) -> PathBuf {
        let d = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/sandbox-tests")
            .join(format!("it-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for sub in ["home/.ssh", "home/Documents", "home/data", "home/work"] {
            std::fs::create_dir_all(d.join(sub)).unwrap();
        }
        for (f, text) in [
            ("home/.ssh/id_rsa", "SECRET"),
            ("home/notes.txt", "NOTES"),
            ("home/data/state.json", "STATE"),
            ("home/work/.env", "ENV"),
            ("home/work/a.txt", "AAA"),
        ] {
            std::fs::write(d.join(f), text).unwrap();
        }
        std::fs::canonicalize(d).unwrap().join("home")
    }

    fn jail(read: Vec<String>, write: Vec<String>, home: &Path) -> Option<Jail> {
        let engine = Engine::detect(LAUNCHER.into());
        if !engine.available() {
            eprintln!("SKIPPED: this kernel has no Landlock (/sys/kernel/security/lsm)");
            return None;
        }
        let rules = SandboxRules {
            deny_read: read,
            deny_write: write,
        };
        Some(Jail::new(engine, Arc::new(Fixed(rules)), home.into()))
    }

    fn run(j: &Jail, work: &Path, script: &str) -> Output {
        let call = SandboxCall {
            bot_id: 1,
            work_dir: work,
            output: "",
        };
        let argv = j.wrap(&call, vec!["/bin/sh".into(), "-c".into(), script.into()]);
        Command::new(&argv[0])
            .args(&argv[1..])
            .current_dir(work)
            .output()
            .unwrap()
    }

    fn out(o: &Output) -> String {
        format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        )
    }

    /// The refusal as the system words it: Landlock gives EACCES, sandbox-exec EPERM.
    fn refused(text: &str) -> bool {
        text.contains("Permission denied") || text.contains("Operation not permitted")
    }

    // FR-gate-18, FR-files-6, FR-gate-17
    #[test]
    fn a_denied_secret_cannot_be_read_but_the_rest_can() {
        let h = home("read");
        let work = h.join("work");
        let rules = vec![
            format!("{}/.ssh/**", h.display()),
            format!("{}/data/**", h.display()),
        ];
        let Some(j) = jail(rules, vec![], &h) else {
            return;
        };
        let denied = run(&j, &work, &format!("cat {}/.ssh/id_rsa", h.display()));
        assert!(!denied.status.success());
        assert!(refused(&out(&denied)), "{}", out(&denied));
        assert!(!out(&denied).contains("SECRET"));
        let state = run(&j, &work, &format!("cat {}/data/state.json", h.display()));
        assert!(refused(&out(&state)));
        let ok = run(
            &j,
            &work,
            &format!("cat {}/notes.txt; cat a.txt", h.display()),
        );
        assert!(ok.status.success(), "{}", out(&ok));
        assert_eq!(out(&ok), "NOTESAAA");
        // the work folder is still written, with new files too
        let w = run(&j, &work, "echo hi > new.txt && cat new.txt");
        assert_eq!(out(&w), "hi\n");
        // the same secret is reachable by a link made inside the work folder? no: links follow the real path
        let link = run(
            &j,
            &work,
            &format!("ln -s {0}/.ssh l && cat l/id_rsa", h.display()),
        );
        assert!(refused(&out(&link)), "{}", out(&link));
    }

    #[test]
    fn a_denied_write_fails_but_reading_it_works() {
        let h = home("write");
        let work = h.join("work");
        let rules = vec![format!("{}/data/**", h.display())];
        let Some(j) = jail(vec![], rules, &h) else {
            return;
        };
        let w = run(
            &j,
            &work,
            &format!("echo x > {}/data/state.json", h.display()),
        );
        assert!(!w.status.success());
        assert!(refused(&out(&w)), "{}", out(&w));
        let rm = run(&j, &work, &format!("rm {}/data/state.json", h.display()));
        assert!(!rm.status.success());
        let r = run(&j, &work, &format!("cat {}/data/state.json", h.display()));
        assert_eq!(out(&r), "STATE");
        assert_eq!(
            std::fs::read_to_string(h.join("data/state.json")).unwrap(),
            "STATE"
        );
        let ok = run(&j, &work, "echo fine > ok.txt");
        assert!(ok.status.success());
    }

    // AppleScript runs in the sandbox (Apple events are not closed by the profile). Only a
    // script that touches no app: one that controls an app may raise the macOS Automation dialog.
    #[test]
    #[cfg(target_os = "macos")]
    fn osascript_runs_inside_the_sandbox() {
        let h = home("osascript");
        let work = h.join("work");
        let Some(j) = jail(vec![format!("{}/.ssh/**", h.display())], vec![], &h) else {
            return;
        };
        let o = run(&j, &work, "osascript -e 'return 1 + 1'");
        assert!(o.status.success(), "{}", out(&o));
        assert_eq!(out(&o).trim(), "2");
    }

    #[test]
    fn a_name_pattern_closes_matching_files_in_the_work_folder() {
        let h = home("name");
        let work = h.join("work");
        let Some(j) = jail(vec!["**/.env*".into()], vec![], &h) else {
            return;
        };
        let env = run(&j, &work, "cat .env");
        assert!(refused(&out(&env)), "{}", out(&env));
        assert!(!out(&env).contains("ENV"));
        let ok = run(&j, &work, "cat a.txt");
        assert_eq!(out(&ok), "AAA");
    }

    #[test]
    fn nothing_closed_means_no_sandbox_and_a_failure_to_apply_runs_nothing() {
        let h = home("open");
        let work = h.join("work");
        let Some(j) = jail(vec![], vec![], &h) else {
            return;
        };
        let call = SandboxCall {
            bot_id: 1,
            work_dir: &work,
            output: "",
        };
        let argv = vec!["/bin/true".to_owned()];
        assert_eq!(j.wrap(&call, argv.clone()), argv);
        assert!(j.blame(&call).is_none());
        // a bad launcher line: the program must not run
        let marker = work.join("ran");
        let o = Command::new(LAUNCHER)
            .args(["__anybot_sandbox", "-X", "y", "--", "/bin/touch"])
            .arg(&marker)
            .output()
            .unwrap();
        assert_eq!(o.status.code(), Some(126));
        assert!(!marker.exists());
        assert!(!j.hidden(1, &h));
    }

    /// `cargo test --release -p anybot-agent --test sandbox -- --ignored --nocapture`
    #[test]
    #[ignore = "timing: run in release"]
    fn starting_a_command_costs_little() {
        let h = home("perf");
        let work = h.join("work");
        let rules = vec![format!("{}/.ssh/**", h.display()), "**/.env*".into()];
        let Some(j) = jail(rules, vec![format!("{}/data/**", h.display())], &h) else {
            return;
        };
        let call = SandboxCall {
            bot_id: 1,
            work_dir: &work,
            output: "",
        };
        let n = 300u32;
        let time = |wrapped: bool| {
            let t = Instant::now();
            for _ in 0..n {
                let mut argv = vec!["/bin/true".to_owned()];
                if wrapped {
                    argv = j.wrap(&call, argv);
                }
                Command::new(&argv[0])
                    .args(&argv[1..])
                    .current_dir(&work)
                    .status()
                    .unwrap();
            }
            t.elapsed() / n
        };
        let plain = time(false);
        let boxed = time(true);
        eprintln!(
            "per command: plain {plain:?}, sandboxed {boxed:?}, extra {:?}",
            boxed.saturating_sub(plain)
        );
        assert!(boxed.saturating_sub(plain).as_millis() <= 20);
    }
}
