//! `install.sh` against a fake computer: a folder standing for `/` with a fake
//! package manager, `sudo` and Python that only write down how they were called.
//! Nothing is installed on the computer running the test.

#[cfg(test)]
mod fake {
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};

    struct Fake {
        script: PathBuf,
        root: PathBuf,
        home: PathBuf,
        data: PathBuf,
        calls: PathBuf,
    }

    fn script() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../install.sh")
    }

    fn write_program(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("#!/bin/sh\n{text}\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    impl Fake {
        /// A Debian-like computer without a desktop: apt (which knows `chromium-browser`, not `chromium`), sudo and Python 3.12.
        fn debian(name: &str) -> Self {
            let dir = anybot_store::scratch::path("app-tests", &format!("install-{name}"));
            let _ = std::fs::remove_dir_all(&dir);
            let f = Self {
                script: dir.join("install.sh"),
                root: dir.join("root"),
                home: dir.join("home"),
                data: dir.join("data"),
                calls: dir.join("calls.txt"),
            };
            std::fs::create_dir_all(&f.home).unwrap();
            let log = f.calls.display().to_string();
            std::fs::create_dir_all(f.root.join("etc")).unwrap();
            std::fs::write(f.root.join("etc/os-release"), "ID=debian\n").unwrap();
            let bin = f.root.join("usr/bin");
            write_program(
                &bin.join("apt-get"),
                &format!("echo \"apt-get $*\" >> {log}"),
            );
            write_program(
                &bin.join("apt-cache"),
                "[ \"$2\" = chromium-browser ] || [ \"$2\" = fonts-noto-cjk ]",
            );
            write_program(
                &bin.join("sudo"),
                &format!("[ \"$1\" = -n ] && exit 0\necho \"sudo $*\" >> {log}\nexec \"$@\""),
            );
            // `python3 -c …` is the version check; `python3 -m venv DIR` puts in a pip that writes down its call and makes the packages' folders
            let pip = dir.join("fake-pip");
            write_program(
                &pip,
                &format!(
                    "echo \"pip $*\" >> {log}\nfor m in pypdf pdfplumber openpyxl docx pptx; do mkdir -p \"$5/$m\"; done"
                ),
            );
            write_program(
                &bin.join("python3"),
                &format!(
                    "[ \"$1\" = -c ] && exit 0\necho \"python3 $*\" >> {log}\nif [ \"$2\" = venv ]; then mkdir -p \"$3/bin\"; cp {} \"$3/bin/pip\"; fi",
                    pip.display()
                ),
            );
            // run from a copy, away from the source folder (which it would build from)
            std::fs::copy(script(), dir.join("install.sh")).unwrap();
            f
        }

        fn run(&self, args: &[&str]) -> Output {
            Command::new("sh")
                .arg(&self.script)
                .args(args)
                .args(["--root", &self.root.display().to_string()])
                .args(["--data", &self.data.display().to_string()])
                .env_clear()
                .env("PATH", format!("{}:/usr/bin:/bin", self.id_bin().display()))
                .env("HOME", &self.home)
                // temporary files stay in the test's folder
                .env("TMPDIR", self.root.parent().unwrap())
                .output()
                .unwrap()
        }

        /// An `id` that says an ordinary person runs this: as root (a cloud container) nothing would ask for `sudo`.
        fn id_bin(&self) -> PathBuf {
            let bin = self.script.with_file_name("id-bin");
            write_program(
                &bin.join("id"),
                "[ \"$*\" = -u ] && { echo 1000; exit 0; }\nexec /usr/bin/id \"$@\"",
            );
            bin
        }

        fn calls(&self) -> String {
            std::fs::read_to_string(&self.calls).unwrap_or_default()
        }

        fn plant(&self, path: &str) {
            write_program(&self.root.join(path), "");
        }
    }

    fn text(o: &Output) -> String {
        format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        )
    }

    // FR-set-33, NFR-set-6
    #[test]
    fn what_is_missing_is_installed_with_one_sudo_and_logged() {
        let f = Fake::debian("missing");
        let o = f.run(&["needs", "--yes"]);
        assert!(o.status.success(), "{}", text(&o));
        let out = text(&o);
        // the packages are named first
        assert!(
            out.contains(
                "system packages to install (apt-get): chromium-browser libreoffice-impress libreoffice-writer fonts-noto-cjk"
            ),
            "{out}"
        );
        let calls = f.calls();
        assert_eq!(calls.matches("sudo ").count(), 1, "{calls}");
        assert!(calls.contains("apt-get update -qq"), "{calls}");
        assert!(
            calls.contains("apt-get install -y chromium-browser libreoffice-impress libreoffice-writer fonts-noto-cjk"),
            "{calls}"
        );
        // a desktop's things are not asked for without one; Python is there already
        assert!(!calls.contains("at-spi2-core") && !calls.contains("python3-venv"));
        // the skills' Python packages go in the folder the Bots read, without sudo
        let py = f.home.join("AnyBot/.tools/python");
        assert!(calls.contains(&format!("python3 -m venv {}", py.join("venv").display())));
        assert!(calls.contains(&format!(
            "pip install --quiet --upgrade --target {} pypdf pdfplumber openpyxl python-docx python-pptx",
            py.join("lib").display()
        )));
        let log = std::fs::read_to_string(f.data.join("install.log")).unwrap();
        assert!(
            log.contains("install needs on linux") && log.contains("run: "),
            "{log}"
        );
    }

    // FR-set-33
    #[test]
    fn what_is_there_is_left_alone_so_it_can_run_again() {
        let f = Fake::debian("again");
        f.plant("usr/bin/chromium");
        f.plant("usr/bin/soffice");
        f.plant("usr/bin/bwrap");
        f.plant("usr/share/fonts/noto/NotoSansCJK-Regular.ttc");
        for m in ["pypdf", "pdfplumber", "openpyxl", "docx", "pptx"] {
            std::fs::create_dir_all(f.home.join("AnyBot/.tools/python/lib").join(m)).unwrap();
        }
        let o = f.run(&["needs", "--yes"]);
        assert!(
            text(&o).contains("everything AnyBot needs is here"),
            "{}",
            text(&o)
        );
        assert!(!f.calls().contains("sudo"), "{}", f.calls());
    }

    // FR-set-31
    #[test]
    fn print_tells_a_program_about_this_computer_and_installs_nothing() {
        let f = Fake::debian("print");
        let o = f.run(&["--print"]);
        assert!(o.status.success());
        let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
        assert_eq!(v["os"], "linux");
        assert_eq!(v["manager"], "apt-get");
        assert_eq!(v["desktop"], false);
        assert_eq!(v["recommended"], "hands");
        let missing: Vec<&str> = v["missing"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|m| m.as_str())
            .collect();
        assert_eq!(
            missing,
            [
                "browser",
                "libreoffice",
                "cjk_font",
                "python_libs",
                "agent_sandbox"
            ]
        );
        assert_eq!(f.calls(), "");
        assert!(!f.data.join("install.log").exists());
    }

    // NFR-set-6
    #[test]
    fn a_dry_run_only_shows_and_without_rights_the_command_is_given() {
        let f = Fake::debian("dry");
        let o = f.run(&["needs", "--yes", "--dry-run"]);
        assert!(text(&o).contains("would run: "), "{}", text(&o));
        assert_eq!(f.calls(), "");
        assert!(!f.data.join("install.log").exists());
        // no way to get the rights: the one line to copy, and the rest still done
        let o = f.run(&["needs", "--yes", "--sudo", "none"]);
        assert!(o.status.success());
        let need = text(&o)
            .lines()
            .find(|l| l.starts_with("need: sudo sh -c '"))
            .map(str::to_owned)
            .unwrap_or_default();
        assert!(need.contains("install -y chromium-browser"), "{}", text(&o));
        assert!(!f.calls().contains("sudo ") && f.calls().contains("pip install"));
    }

    // FR-set-31
    #[test]
    fn hands_installs_the_program_and_pairs() {
        let f = Fake::debian("hands");
        f.plant("usr/bin/chromium");
        let bin = f.root.join("anybot");
        write_program(
            &bin,
            &format!("echo \"anybot $*\" >> {}", f.calls.display()),
        );
        let o = f.run(&[
            "hands",
            "10.0.0.5",
            "482913",
            "--yes",
            "--skip-packages",
            "--bin",
            &bin.display().to_string(),
        ]);
        assert!(o.status.success(), "{}", text(&o));
        assert!(f.home.join(".local/bin/anybot").is_file());
        assert!(
            f.calls().contains("anybot join 10.0.0.5 482913"),
            "{}",
            f.calls()
        );
        assert!(text(&o).contains("skipping system packages"));
        // no release list to be had: it says how to give a program
        let f = Fake::debian("nobin");
        let o = f.run(&[
            "app",
            "--yes",
            "--skip-packages",
            "--from",
            "file:///nowhere",
        ]);
        assert!(!o.status.success());
        assert!(text(&o).contains("--bin"), "{}", text(&o));
    }

    // FR-set-31: `curl … | sh`, no source folder and no words after it: the published AnyBot, to use here,
    // without a question, a compiler or a password first
    #[test]
    fn alone_it_takes_the_published_program_and_leaves_the_big_packages_for_later() {
        let f = Fake::debian("published");
        let o = f.run(&["--dry-run"]);
        let out = text(&o);
        assert!(o.status.success(), "{out}");
        assert!(
            out.contains(
                "from https://github.com/igs170911/AnyBot/releases/latest/download/latest.json"
            ),
            "{out}"
        );
        assert!(out.contains("app menu"), "{out}");
        assert!(
            !out.contains("system packages") && !out.contains("sudo"),
            "{out}"
        );
        assert!(!out.contains("Rust"), "{out}");
        // a hand has no page to get them from later
        let o = f.run(&["hands", "10.0.0.5", "482913", "--dry-run"]);
        let out = text(&o);
        assert!(
            out.contains("releases/latest/download") && out.contains("system packages"),
            "{out}"
        );
    }

    // FR-set-31: one install, the same on every run: app menu, background host, the `anybot` command
    #[test]
    fn app_puts_in_the_menu_a_background_host_and_the_command() {
        let f = Fake::debian("app");
        f.plant("usr/bin/chromium");
        let bin = f.root.join("anybot");
        write_program(&bin, "exit 0");
        let o = f.run(&[
            "app",
            "--yes",
            "--skip-packages",
            "--desktop",
            "yes",
            "--bin",
            &bin.display().to_string(),
        ]);
        assert!(o.status.success(), "{}", text(&o));
        let lib = f.home.join(".local/lib/anybot2");
        assert!(lib.join("anybot-host").is_file());
        // no desktop window built from a given program: the menu opens the browser
        assert!(lib.join("anybot-open").is_file());
        let menu =
            std::fs::read_to_string(f.home.join(".local/share/applications/anybot2.desktop"))
                .unwrap();
        assert!(
            menu.contains("Name=AnyBot\n") && menu.contains("anybot-open"),
            "{menu}"
        );
        let unit =
            std::fs::read_to_string(f.home.join(".config/systemd/user/anybot2.service")).unwrap();
        assert!(unit.contains("anybot2/anybot-host"), "{unit}");
        let link = std::fs::read_link(f.home.join(".local/bin/anybot")).unwrap();
        assert_eq!(link, lib.join("anybot-host"));
        // another program at ~/.local/bin/anybot (the old AnyBot) is never replaced
        let f = Fake::debian("app-old");
        std::fs::create_dir_all(f.home.join(".local/bin")).unwrap();
        write_program(&f.home.join(".local/bin/anybot"), "echo old");
        let o = f.run(&[
            "app",
            "--yes",
            "--skip-packages",
            "--bin",
            &bin.display().to_string(),
        ]);
        assert!(o.status.success(), "{}", text(&o));
        assert!(text(&o).contains("left alone"), "{}", text(&o));
        let old = std::fs::read_to_string(f.home.join(".local/bin/anybot")).unwrap();
        assert!(old.contains("echo old"));
        // and uninstall takes AnyBot away, the data stays
        let o = f.run(&["--uninstall"]);
        assert!(o.status.success(), "{}", text(&o));
        assert!(!f.home.join(".local/lib/anybot2").exists());
        assert!(f.home.join(".local/bin/anybot").exists());
    }

    /// A release list in the format AnyBot updates itself from (#138), with
    /// this computer's program at `file://` and a checksum `sha`.
    fn release(f: &Fake, sha: Option<&str>) -> (PathBuf, PathBuf) {
        let dir = f.root.parent().unwrap().join("release");
        std::fs::create_dir_all(&dir).unwrap();
        let program = dir.join("anybot-linux");
        write_program(
            &program,
            &format!("echo \"anybot $*\" >> {}", f.calls.display()),
        );
        let real = Command::new("sha256sum").arg(&program).output().unwrap();
        let real = String::from_utf8_lossy(&real.stdout)
            .split(' ')
            .next()
            .unwrap()
            .to_owned();
        let entry = |os: &str, arch: &str, url: String| anybot_update::FileEntry {
            os: os.into(),
            arch: arch.into(),
            url,
            sha256: sha.unwrap_or(&real).to_owned(),
            size: 1,
        };
        let r = anybot_update::Release {
            version: "0.2.0".into(),
            date: "2026-12-20".into(),
            notes: [("en".to_owned(), "fixes {braces} and \"quotes\"".to_owned())].into(),
            files: vec![
                entry("macos", "aarch64", "file:///nowhere/mac".into()),
                entry(
                    "linux",
                    std::env::consts::ARCH,
                    format!("file://{}", program.display()),
                ),
            ],
        };
        std::fs::write(dir.join("latest.json"), anybot_update::release_text(&r)).unwrap();
        (dir, program)
    }

    // FR-set-31
    #[test]
    fn the_program_comes_from_the_release_list_and_its_checksum_is_checked() {
        let f = Fake::debian("from");
        let (dir, _) = release(&f, None);
        let from = format!("file://{}", dir.display());
        let o = f.run(&[
            "hands",
            "10.0.0.5",
            "482913",
            "--yes",
            "--skip-packages",
            "--from",
            &from,
        ]);
        assert!(o.status.success(), "{}", text(&o));
        assert!(f.home.join(".local/bin/anybot").is_file());
        assert!(
            f.calls().contains("anybot join 10.0.0.5 482913"),
            "{}",
            f.calls()
        );
        // a program that does not match the list is not installed
        let f = Fake::debian("from-bad");
        let (dir, _) = release(&f, Some(&"0".repeat(64)));
        let from = format!("file://{}", dir.display());
        let o = f.run(&["app", "--yes", "--skip-packages", "--from", &from]);
        assert!(!o.status.success());
        assert!(
            text(&o).contains("does not match the release list"),
            "{}",
            text(&o)
        );
        assert!(!f.home.join(".local/bin/anybot").exists());
    }
}
