//! `install.sh` against a fake computer: a folder standing for `/` with a fake
//! package manager, `sudo` and Python that only write down how they were called.
//! Nothing is installed on the computer running the test.

#[cfg(test)]
#[path = "install_sh/computer.rs"]
mod computer;

#[cfg(test)]
mod fake {
    use std::path::PathBuf;
    use std::process::Command;

    use crate::computer::{Fake, text, write_program};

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
        f.plant_node("v22.4.0");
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
                "agent_sandbox",
                "node"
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
    fn alone_it_takes_the_published_program_with_everything_it_needs() {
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
            out.contains("system packages to install (apt-get): chromium-browser libreoffice"),
            "{out}"
        );
        assert!(!out.contains("Rust"), "{out}");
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
        // through the person's own PATH, or Claude Code and the like are "not installed"
        assert!(
            unit.contains("anybot2/anybot-host\" __anybot_run\n"),
            "{unit}"
        );
        let open = std::fs::read_to_string(lib.join("anybot-open")).unwrap();
        assert!(
            open.contains("nohup \"$(dirname \"$0\")/anybot-host\" __anybot_run >"),
            "{open}"
        );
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

    // `make install`: says which coding agents AnyBot finds; without a terminal nothing of another maker is put in
    #[test]
    fn app_says_which_coding_agents_are_found_and_how_to_install_the_others() {
        let f = Fake::debian("agents");
        let bin = f.anybot();
        write_program(&f.home.join(".opencode/bin/opencode"), "");
        let args = ["app", "--yes", "--skip-packages", "--bin", bin.as_str()];
        let out = text(&f.run(&args));
        let at = f.home.join(".opencode/bin/opencode");
        assert!(
            out.contains(&format!("found opencode: {}", at.display())),
            "{out}"
        );
        for a in ["claude", "codex"] {
            assert!(
                out.contains(&format!("not here: {a} (to install it: curl")),
                "{out}"
            );
        }
    }

    // the screen works from the first start, on the host and on a hand; without a desktop nothing is fetched
    #[test]
    fn what_the_screen_needs_is_fetched_with_the_install_and_a_failure_does_not_end_it() {
        let run = |name: &str, mode: &[&str], desktop: &str, driver: &str| {
            let f = Fake::debian(name);
            let bin = f.root.join("anybot");
            let log = f.calls.display();
            let body = format!(
                "echo \"anybot $*\" >> {log}\n[ \"$1\" != __anybot_screen_driver ] || {{ {driver}; }}"
            );
            write_program(&bin, &body);
            let bin = bin.display().to_string();
            let rest = [
                "--yes",
                "--skip-packages",
                "--desktop",
                desktop,
                "--bin",
                &bin,
            ];
            let o = f.run(&[mode, &rest].concat());
            assert!(o.status.success(), "{}", text(&o));
            let asked = format!("anybot __anybot_screen_driver {}\n", f.data.display());
            (text(&o), f.calls().contains(&asked))
        };
        let (out, asked) = run("screen-app", &["app"], "yes", "true");
        assert!(asked && out.contains("screen: ready to use"), "{out}");
        let hands = ["hands", "10.0.0.5", "482913"];
        let (out, asked) = run("screen-hand", &hands, "yes", "true");
        assert!(asked && out.contains("screen: ready to use"), "{out}");
        let offline = "echo 'download_failed: offline' >&2; exit 1";
        let (out, _) = run("screen-offline", &["app"], "yes", offline);
        assert!(
            out.contains("screen: not yet (download_failed: offline)"),
            "{out}"
        );
        assert!(out.contains("app menu"), "the rest goes on: {out}");
        let (out, asked) = run("screen-none", &["app"], "no", "true");
        assert!(!asked && !out.contains("screen:"), "{out}");
    }

    // a version from before `__anybot_run` is started as it always was, or the service would not start
    #[test]
    fn an_older_program_is_started_without_what_it_does_not_know() {
        let f = Fake::debian("older");
        let bin = f.root.join("anybot");
        write_program(
            &bin,
            "[ $# = 0 ] || { echo \"unknown argument\" >&2; exit 1; }",
        );
        let bin = bin.display().to_string();
        let o = f.run(&["app", "--yes", "--skip-packages", "--bin", &bin]);
        assert!(o.status.success(), "{}", text(&o));
        let unit = f.home.join(".config/systemd/user/anybot2.service");
        let unit = std::fs::read_to_string(unit).unwrap();
        assert!(unit.contains("anybot2/anybot-host\"\n"), "{unit}");
    }

    // from a release, what the package manager cannot install does not keep AnyBot itself away
    #[test]
    fn a_published_program_is_installed_even_when_the_packages_are_not() {
        let f = Fake::debian("published-soft");
        write_program(&f.root.join("usr/bin/apt-get"), "exit 100");
        let (dir, _) = release(&f, None);
        let from = format!("file://{}", dir.display());
        let text_of = std::fs::read_to_string(&f.script).unwrap();
        let ours = text_of.replace(
            "PUBLISHED=https://github.com/igs170911/AnyBot/releases/latest/download",
            &format!("PUBLISHED={from}"),
        );
        assert_ne!(ours, text_of);
        std::fs::write(&f.script, ours).unwrap();
        let o = f.run(&["hands", "10.0.0.5", "482913", "--yes"]);
        let out = text(&o);
        assert!(o.status.success(), "{out}");
        assert!(
            out.contains("installing system packages failed") && out.contains("get the rest later"),
            "{out}"
        );
        assert!(
            f.home.join(".local/lib/anybot2/anybot-host").is_file(),
            "{out}"
        );
        // asked for the needs alone, it is a failure
        assert!(!f.run(&["needs", "--yes"]).status.success());
    }

    // FR-set-33: a system's own Node.js that is too old is left alone, and AnyBot itself brings one; a hand needs none
    #[test]
    fn a_too_old_node_is_left_alone_and_anybot_brings_its_own() {
        let f = Fake::debian("node");
        f.plant_node("v18.19.1");
        let bin = f.root.join("anybot");
        write_program(
            &bin,
            &format!("echo \"anybot $*\" >> {}", f.calls.display()),
        );
        let bin = bin.display().to_string();
        let rest = ["--yes", "--bin", bin.as_str()];
        let o = f.run(&[&["hands"], &rest[..]].concat());
        assert!(o.status.success() && !f.calls().contains("__anybot_node"));
        let o = f.run(&[&["app"], &rest[..]].concat());
        let calls = f.calls();
        assert!(
            calls.contains("anybot __anybot_node\n") && !calls.contains("nodejs"),
            "{calls}"
        );
        assert!(text(&o).contains("Node.js: ready to use"), "{}", text(&o));
        // one new enough: nothing to bring
        f.plant_node("v22.4.0");
        std::fs::remove_file(&f.calls).unwrap();
        f.run(&[&["app"], &rest[..]].concat());
        assert!(!f.calls().contains("__anybot_node"), "{}", f.calls());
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
