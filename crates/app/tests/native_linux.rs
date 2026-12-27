//! The Linux packages' shell parts against a fake computer (#789): `anybot-run`, which every
//! service starts through, and the `anybot` command's `run-as` and install step. `systemctl`,
//! `getent`, `runuser` and `chown` are stand-ins that write down how they were called.

#[cfg(test)]
mod fake {
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};
    use std::time::{Duration, Instant};

    fn source(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/native")
            .join(name)
    }

    fn write_program(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("#!/bin/sh\n{text}\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Runs it, trying again while the kernel says the script is still being written: another
    /// test's child, between its fork and its exec, briefly holds our just-written file open.
    fn output_when_free(run: &mut Command) -> Output {
        for _ in 0..200 {
            match run.output() {
                Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                o => return o.unwrap(),
            }
        }
        run.output().unwrap()
    }

    fn text(o: &Output) -> String {
        format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        )
    }

    struct Computer {
        dir: PathBuf,
        bin: PathBuf,
        /// The person's home (account `bob`, uid 1001).
        home: PathBuf,
        /// The folder standing for `/`.
        root: PathBuf,
        calls: PathBuf,
    }

    impl Computer {
        fn new(name: &str, shell: &str) -> Self {
            let dir = anybot_store::scratch::path("app-tests", &format!("native-{name}"));
            let _ = std::fs::remove_dir_all(&dir);
            let c = Self {
                bin: dir.join("bin"),
                home: dir.join("home bob"),
                root: dir.join("root"),
                calls: dir.join("calls.txt"),
                dir,
            };
            std::fs::create_dir_all(&c.home).unwrap();
            std::fs::create_dir_all(&c.root).unwrap();
            let (home, log) = (c.home.display(), c.calls.display());
            write_program(
                &c.bin.join("getent"),
                &format!(
                    "case \"$2\" in\n\
                     bob|1001|\"$(id -u)\") echo \"bob:x:1001:1001::{home}:{shell}\" ;;\n\
                     root|0) echo 'root:x:0:0::/root:/bin/sh' ;;\n\
                     *) exit 2 ;;\nesac"
                ),
            );
            for p in ["systemctl", "chown"] {
                write_program(&c.bin.join(p), &format!("echo \"{p} $*\" >> '{log}'"));
            }
            // only a folder made for the person is made; the host itself is not run
            write_program(
                &c.bin.join("runuser"),
                &format!(
                    "echo \"runuser $*\" >> '{log}'\nshift 3\n[ \"$1\" = mkdir ] && exec \"$@\"\nexit 0"
                ),
            );
            c
        }

        fn cli(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
            Command::new("sh")
                .arg(source("linux-cli"))
                .args(args)
                .env_clear()
                .env("PATH", format!("{}:/usr/bin:/bin", self.bin.display()))
                .env("HOME", &self.home)
                .env("ANYBOT_ROOT", &self.root)
                .envs(env.iter().copied())
                .output()
                .unwrap()
        }

        fn calls(&self) -> String {
            std::fs::read_to_string(&self.calls).unwrap_or_default()
        }

        fn units(&self, name: &str) -> PathBuf {
            self.root
                .join("etc/systemd/system")
                .join(format!("{name}.service.d/account.conf"))
        }

        fn data(&self) -> PathBuf {
            self.home.join(".local/share/anybot")
        }
    }

    /// `anybot-run` copied beside a stand-in host that writes down where it finds things.
    fn launch(c: &Computer) -> String {
        let lib = c.dir.join("lib");
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::copy(source("anybot-run"), lib.join("anybot-run")).unwrap();
        write_program(
            &lib.join("anybot-host"),
            "echo \"PATH=$PATH\"\nfor p in claude opencode node fromlogin; do echo \"$p=$(command -v $p)\"; done\necho \"args=$*\"",
        );
        let mut run = Command::new(lib.join("anybot-run"));
        run
            .args(["--data", "/d"])
            .env_clear()
            // what systemd gives a service
            .env("PATH", format!("{}:/usr/bin:/bin", c.bin.display()))
            .env("HOME", &c.home);
        let o = output_when_free(&mut run);
        assert!(o.status.success(), "{}", text(&o));
        text(&o)
    }

    /// The program itself started with `args` the way a user service starts it: a bare PATH.
    fn real_program(c: &Computer, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_anybot"))
            .args(args)
            .env_clear()
            .env("PATH", format!("{}:/usr/bin:/bin", c.bin.display()))
            .env("HOME", &c.home)
            .output()
            .unwrap()
    }

    // what `make install` and the desktop app start: the same places, with no script beside the program
    #[test]
    fn the_program_started_by_a_service_looks_where_the_persons_terminal_does() {
        let c = Computer::new("run-built-in", "/bin/sh");
        let o = real_program(&c, &["__anybot_run", "--print-path"]);
        assert!(o.status.success(), "{}", text(&o));
        let home = c.home.display();
        // both are there before the folders are: an agent put in later is found without a restart
        for d in [".local/bin", ".opencode/bin", "AnyBot/.tools/node/bin"] {
            let out = text(&o);
            assert!(
                out.trim().split(':').any(|p| p == format!("{home}/{d}")),
                "{d}: {out}"
            );
        }
        // and then it is this very program that goes on, with the arguments after
        let o = real_program(&c, &["__anybot_run", "__anybot_version"]);
        assert_eq!(text(&o).trim(), env!("CARGO_PKG_VERSION"));
    }

    fn login_with(c: &Computer, shell: &Path) {
        let getent = std::fs::read_to_string(c.bin.join("getent")).unwrap();
        std::fs::write(
            c.bin.join("getent"),
            getent.replace("SHELL_HERE", &shell.display().to_string()),
        )
        .unwrap();
    }

    fn plant_programs(c: &Computer) {
        write_program(&c.home.join(".local/bin/claude"), "");
        write_program(&c.home.join(".opencode/bin/opencode"), "");
        write_program(&c.home.join(".nvm/versions/node/v9.11.0/bin/node"), "");
        write_program(&c.home.join(".nvm/versions/node/v20.1.0/bin/node"), "");
        write_program(&c.home.join("login-bin/fromlogin"), "");
    }

    #[test]
    fn a_service_finds_the_persons_own_programs_and_login_path_first() {
        let c = Computer::new("run", "SHELL_HERE");
        // a login shell that adds its own folder, as ~/.profile or ~/.zshrc would
        let shell = c.dir.join("login-shell");
        write_program(
            &shell,
            "PATH=\"$HOME/login-bin:$PATH\"; echo 'welcome banner'; exec /bin/sh -c \"$2\"",
        );
        login_with(&c, &shell);
        plant_programs(&c);
        let out = launch(&c);
        let home = c.home.display();
        assert!(
            out.contains(&format!("claude={home}/.local/bin/claude")),
            "{out}"
        );
        // the maker's installer puts it in a folder of its own, which only ~/.bashrc names
        assert!(
            out.contains(&format!("opencode={home}/.opencode/bin/opencode")),
            "{out}"
        );
        // nvm's newest Node is on the path (after the system's own, as a terminal without nvm)
        assert!(
            out.contains(&format!("{home}/.nvm/versions/node/v20.1.0/bin")),
            "{out}"
        );
        assert!(!out.contains("v9.11.0"), "{out}");
        assert!(
            out.contains(&format!("fromlogin={home}/login-bin/fromlogin")),
            "{out}"
        );
        // only AnyBot's own Node.js (there when the person's is missing or too old) goes before it
        assert!(
            out.contains(&format!(
                "PATH={home}/AnyBot/.tools/node/bin:{home}/login-bin:"
            )),
            "{out}"
        );
        assert!(out.contains("args=--data /d"), "{out}");
    }

    // what an interactive shell does when the person's ~/.bashrc hangs
    #[test]
    fn a_login_shell_that_hangs_and_ignores_term_does_not_keep_anybot_from_starting() {
        let c = Computer::new("run-hang", "SHELL_HERE");
        let shell = c.dir.join("login-shell");
        write_program(
            &shell,
            "trap '' TERM; n=0; while [ $n -lt 30 ]; do sleep 1; n=$((n+1)); done",
        );
        login_with(&c, &shell);
        plant_programs(&c);
        let began = Instant::now();
        let out = launch(&c);
        assert!(began.elapsed() < Duration::from_secs(15), "{out}");
        assert!(
            out.contains(&format!("claude={}/.local/bin/claude", c.home.display())),
            "{out}"
        );
    }

    #[test]
    fn without_a_usable_login_shell_the_usual_places_still_count() {
        let c = Computer::new("run-noshell", "/no/such/shell");
        plant_programs(&c);
        let out = launch(&c);
        // the folder is looked in; this computer's own /etc/profile may put another claude before it
        assert!(
            out.contains(&format!(":{}/.local/bin:", c.home.display())),
            "{out}"
        );
        assert!(out.contains("fromlogin=\n"), "{out}");
        assert!(out.contains(":/usr/bin:"), "{out}");
    }

    #[test]
    fn run_as_moves_the_server_to_the_persons_account_and_copies_old_data() {
        let c = Computer::new("run-as", "/bin/sh");
        let old = c.root.join("var/lib/anybot");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("anybot.db"), "old").unwrap();
        let o = c.cli(&["run-as", "bob"], &[]);
        assert!(o.status.success(), "{}", text(&o));
        let data = c.data();
        let conf = std::fs::read_to_string(c.units("anybot")).unwrap();
        assert!(conf.contains("User=bob\n"), "{conf}");
        assert!(conf.contains("StateDirectory=\n"), "{conf}");
        assert!(
            conf.contains(&format!(
                "ExecStart=\nExecStart=/usr/lib/anybot/anybot-run --data \"{}\"",
                data.display()
            )),
            "{conf}"
        );
        let hand = std::fs::read_to_string(c.units("anybot-native-hand")).unwrap();
        assert!(
            hand.contains(&format!(
                "ConditionPathExists=\nConditionPathExists={}-hand/hand.json",
                data.display()
            )),
            "{hand}"
        );
        assert!(hand.contains("User=bob\n"), "{hand}");
        // the old data is copied, not moved
        assert_eq!(
            std::fs::read_to_string(data.join("anybot.db")).unwrap(),
            "old"
        );
        assert!(old.join("anybot.db").is_file());
        let calls = c.calls();
        assert!(
            calls.contains(&format!("chown -R bob: {}", data.display())),
            "{calls}"
        );
        assert!(calls.contains("systemctl daemon-reload"), "{calls}");
        assert!(
            calls.contains("systemctl restart anybot.service"),
            "{calls}"
        );
        // later commands use the chosen account and its folder
        let o = c.cli(&["reset-password"], &[]);
        assert!(o.status.success(), "{}", text(&o));
        assert!(
            c.calls().contains(&format!(
                "runuser -u bob -- /usr/lib/anybot/anybot-host reset-password --data {}",
                data.display()
            )),
            "{}",
            c.calls()
        );
        // and back: without the files the package's own `anybot` account is used again
        let o = c.cli(&["run-as", "anybot"], &[]);
        assert!(o.status.success(), "{}", text(&o));
        assert!(!c.units("anybot").exists());
    }

    #[test]
    fn data_already_in_the_persons_folder_is_kept_and_root_is_refused() {
        let c = Computer::new("run-as-keep", "/bin/sh");
        let old = c.root.join("var/lib/anybot");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("anybot.db"), "old").unwrap();
        std::fs::create_dir_all(c.data()).unwrap();
        std::fs::write(c.data().join("anybot.db"), "mine").unwrap();
        assert!(c.cli(&["run-as", "bob"], &[]).status.success());
        assert_eq!(
            std::fs::read_to_string(c.data().join("anybot.db")).unwrap(),
            "mine"
        );
        assert!(!c.calls().contains("chown"), "{}", c.calls());
        let o = c.cli(&["run-as", "root"], &[]);
        assert!(!o.status.success());
        assert!(text(&o).contains("does not run as root"), "{}", text(&o));
        let o = c.cli(&["run-as", "nobody-here"], &[]);
        assert!(text(&o).contains("No such account"), "{}", text(&o));
    }

    fn user_of(c: &Computer) -> Option<String> {
        let conf = std::fs::read_to_string(c.units("anybot")).ok()?;
        conf.lines()
            .find_map(|l| l.strip_prefix("User=").map(str::to_owned))
    }

    #[test]
    fn installing_with_sudo_or_pkexec_runs_as_that_person() {
        for (name, env) in [
            ("sudo", ("SUDO_USER", "bob")),
            ("pkexec", ("PKEXEC_UID", "1001")),
        ] {
            let c = Computer::new(&format!("installed-{name}"), "/bin/sh");
            let o = c.cli(&["__installed", "fresh"], &[env]);
            assert!(o.status.success(), "{}", text(&o));
            assert_eq!(user_of(&c).as_deref(), Some("bob"), "{name}");
            let calls = c.calls();
            assert!(
                calls.contains("systemctl enable --now anybot.service"),
                "{calls}"
            );
            assert!(!calls.contains("restart"), "{calls}");
        }
    }

    #[test]
    fn installing_as_root_itself_keeps_the_package_account() {
        for env in [&[][..], &[("SUDO_USER", "root")][..]] {
            let c = Computer::new("installed-root", "/bin/sh");
            let o = c.cli(&["__installed", "fresh"], env);
            assert!(o.status.success(), "{}", text(&o));
            assert_eq!(user_of(&c), None);
            assert!(c.calls().contains("systemctl enable --now anybot.service"));
        }
    }

    #[test]
    fn an_upgrade_moves_an_old_install_once_and_then_keeps_the_choice() {
        let c = Computer::new("installed-upgrade", "/bin/sh");
        let o = c.cli(&["__installed", "upgrade"], &[("SUDO_USER", "bob")]);
        assert!(o.status.success(), "{}", text(&o));
        assert_eq!(user_of(&c).as_deref(), Some("bob"));
        assert!(c.calls().contains("systemctl restart anybot.service"));
        // a later upgrade by someone else (or AnyBot's own update) changes nothing
        std::fs::remove_file(&c.calls).unwrap();
        let o = c.cli(&["__installed", "upgrade"], &[("SUDO_USER", "carol")]);
        assert!(o.status.success(), "{}", text(&o));
        assert_eq!(user_of(&c).as_deref(), Some("bob"));
        let calls = c.calls();
        assert!(
            calls.contains("systemctl try-restart anybot.service anybot-native-hand.service"),
            "{calls}"
        );
        assert!(!calls.contains("systemctl restart"), "{calls}");
    }
}
