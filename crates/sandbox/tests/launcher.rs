//! The launcher child on its own: what it says and exits with when its line is
//! wrong or the program is missing, and that a fully applied sandbox still
//! reports a program it cannot start. Only child processes are started.

#[cfg(test)]
mod launcher {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};

    const LAUNCHER: &str = env!("CARGO_BIN_EXE_anybot_sandbox_launch");

    fn dir(name: &str) -> PathBuf {
        let d = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/sandbox-tests")
            .join(format!("launcher-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("work")).unwrap();
        std::fs::canonicalize(d).unwrap()
    }

    fn launch(args: &[&str]) -> Output {
        Command::new(LAUNCHER)
            .arg("__anybot_sandbox")
            .args(args)
            .output()
            .unwrap()
    }

    fn err(o: &Output) -> String {
        String::from_utf8_lossy(&o.stderr).into_owned()
    }

    #[test]
    fn a_line_without_the_separator_runs_nothing() {
        let o = launch(&["-R", "/x"]);
        assert_eq!(o.status.code(), Some(126));
        assert!(err(&o).contains("少了 --"), "{}", err(&o));
        assert!(err(&o).contains("指令沒有執行"));
    }

    #[test]
    fn a_separator_with_no_program_runs_nothing() {
        let o = launch(&["-R", "/x", "--"]);
        assert_eq!(o.status.code(), Some(126));
        assert!(err(&o).contains("沒有要執行的程式"), "{}", err(&o));
    }

    #[test]
    fn a_flag_without_its_value_runs_nothing() {
        let o = launch(&["-C"]);
        assert_eq!(o.status.code(), Some(126));
        assert!(err(&o).contains("-C 後面少了值"), "{}", err(&o));
    }

    #[test]
    fn an_unknown_flag_runs_nothing() {
        let o = launch(&["-Z", "1", "--", "/bin/true"]);
        assert_eq!(o.status.code(), Some(126));
        assert!(err(&o).contains("看不懂 -Z"), "{}", err(&o));
    }

    #[test]
    fn a_program_that_cannot_start_inside_the_applied_sandbox_exits_127_and_names_it() {
        let d = dir("missing");
        let work = d.join("work");
        let home = d.join("home");
        std::fs::create_dir_all(home.join(".ssh")).unwrap();
        let ssh = format!("{}/.ssh/**", home.display());
        let o = launch(&[
            "-R",
            &ssh,
            "-R",
            "**/.env*",
            "-W",
            &format!("{}/data/**", home.display()),
            "-C",
            &work.to_string_lossy(),
            "-H",
            &home.to_string_lossy(),
            "--",
            "/definitely/not/a/program",
        ]);
        let text = err(&o);
        if text.contains("Landlock") {
            eprintln!("SKIPPED: this kernel has no Landlock");
            return;
        }
        assert_eq!(o.status.code(), Some(127), "{text}");
        assert!(
            text.contains("無法執行 /definitely/not/a/program"),
            "{text}"
        );
    }

    #[test]
    fn an_applied_sandbox_still_lets_the_program_run_what_is_allowed() {
        let d = dir("runs");
        let work = d.join("work");
        let o = Command::new(LAUNCHER)
            .args(["__anybot_sandbox", "-R", "/nonexistent/secret/**", "-C"])
            .arg(&work)
            .arg("-H")
            .arg(d.join("home"))
            .args(["--", "/bin/echo", "hello"])
            .output()
            .unwrap();
        let text = err(&o);
        if text.contains("Landlock") {
            return;
        }
        assert_eq!(String::from_utf8_lossy(&o.stdout), "hello\n", "{text}");
        assert_eq!(o.status.code(), Some(0));
    }
}
