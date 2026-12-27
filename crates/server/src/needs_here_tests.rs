//! Unit tests for `needs_here`.
use super::*;
use anybot_tools::needs::{Found, State};
use std::os::unix::fs::{MetadataExt, PermissionsExt};

fn found(id: &str, state: State) -> Found {
    Found {
        id: id.into(),
        state,
        version: String::new(),
        at: String::new(),
    }
}

fn program(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!("#!/bin/sh\n{text}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A fake computer: a package manager, `pkexec` and Python that write down how they were called.
fn fake(name: &str) -> (Probe, PathBuf, PathBuf) {
    let dir = anybot_store::scratch::path("server-tests", &format!("needs-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    let calls = dir.join("calls.txt");
    let log = calls.display();
    let probe = Probe {
        root: dir.join("root"),
        home: dir.join("home"),
        os: "linux".into(),
        desktop: false,
    };
    std::fs::create_dir_all(&probe.home).unwrap();
    std::fs::create_dir_all(probe.root.join("etc")).unwrap();
    std::fs::write(probe.root.join("etc/os-release"), "ID=arch\n").unwrap();
    let bin = probe.root.join("usr/bin");
    program(&bin.join("pacman"), &format!("echo \"pacman $*\" >> {log}"));
    program(
        &bin.join("pkexec"),
        &format!("echo \"pkexec $*\" >> {log}\nexec \"$@\""),
    );
    let pip = dir.join("fake-pip");
    program(
        &pip,
        "for m in pypdf pdfplumber openpyxl docx pptx; do mkdir -p \"$5/$m\"; done",
    );
    program(
        &bin.join("python3"),
        &format!(
            "[ \"$1\" = -c ] && exit 0\nmkdir -p \"$3/bin\"; cp {} \"$3/bin/pip\"",
            pip.display()
        ),
    );
    (probe, dir.join("data"), calls)
}

/// Whether these tests run as root (a cloud container): root installs without asking, so there is
/// no password and no command to copy. A file just made belongs to who runs the tests.
fn as_root(calls: &Path) -> bool {
    std::fs::metadata(calls.parent().unwrap()).unwrap().uid() == 0
}

// FR-set-34
#[test]
fn the_start_names_what_is_missing_and_says_nothing_when_all_is_there() {
    let mut r = Report {
        items: vec![found("browser", State::Ok), found("python", State::Old)],
        manager: String::new(),
    };
    let line = startup_line(&r).unwrap();
    assert!(line.contains("python") && !line.contains("browser"));
    r.items[1].state = State::Ok;
    assert_eq!(startup_line(&r), None);
}

#[tokio::test]
async fn this_computer_can_be_checked() {
    let r = report().await;
    assert!(r.items.iter().any(|f| f.id == "browser"));
}

// FR-set-33, FR-set-34
#[tokio::test]
async fn install_asks_for_the_password_once_on_a_desktop() {
    let (mut probe, data, calls) = fake("pkexec");
    probe.desktop = true;
    assert!(can_ask_password(&probe));
    let t = Target {
        probe: &probe,
        data: &data,
        ask_password: true,
        packages: true,
    };
    let o = install(&t).await;
    assert_eq!(o, Outcome::default());
    let c = std::fs::read_to_string(&calls).unwrap();
    let asked = usize::from(!as_root(&calls));
    assert_eq!(c.matches("pkexec ").count(), asked, "{c}");
    assert!(
        c.contains(
            "pacman -S --needed --noconfirm chromium libreoffice-fresh noto-fonts-cjk at-spi2-core"
        ),
        "{c}"
    );
    // the skills' packages are in, without a password, and everything is logged
    assert_eq!(
        check(&probe)
            .items
            .iter()
            .find(|f| f.id == "python_libs")
            .map(|f| f.state),
        Some(State::Ok)
    );
    assert!(
        std::fs::read_to_string(data.join("install.log"))
            .unwrap()
            .contains("run: ")
    );
}

// FR-set-34
#[tokio::test]
async fn without_a_way_to_ask_the_command_to_copy_is_given() {
    let (probe, data, calls) = fake("none");
    assert!(!can_ask_password(&probe));
    let t = Target {
        probe: &probe,
        data: &data,
        ask_password: false,
        packages: true,
    };
    let o = install(&t).await;
    assert_eq!(o.failed, None);
    let ran = std::fs::read_to_string(&calls).unwrap_or_default();
    assert!(!ran.contains("pkexec"), "{ran}");
    if as_root(&calls) {
        assert_eq!(o.command, None);
        assert!(ran.contains("pacman -S --needed"), "{ran}");
        return;
    }
    let cmd = o.command.unwrap();
    assert!(
        cmd.starts_with("sudo sh -c '") && cmd.contains("pacman -S --needed"),
        "{cmd}"
    );
}

#[test]
fn a_failure_keeps_the_last_words() {
    let o = outcome("missing: x\nanybot install: installing failed\n\n", false);
    assert_eq!(
        o.failed.as_deref(),
        Some("anybot install: installing failed")
    );
    assert_eq!(o.command, None);
}

#[test]
fn the_command_to_run_as_administrator_is_read_from_the_installers_words() {
    let line = "DEBIAN_FRONTEND=noninteractive /usr/bin/apt-get install -y libreoffice-writer";
    assert_eq!(root_line(&format!("sudo sh -c '{line}'")), Some(line));
    assert_eq!(root_line("Homebrew (https://brew.sh) to install: x"), None);
}

#[test]
fn a_wrong_password_is_told_apart_from_a_failed_install() {
    assert_eq!(root_outcome(true, ""), Root::Done);
    assert_eq!(
        root_outcome(
            false,
            "Sorry, try again.\nsudo: 1 incorrect password attempt\n"
        ),
        Root::WrongPassword
    );
    assert_eq!(
        root_outcome(false, "E: Unable to locate package x\n"),
        Root::Failed("E: Unable to locate package x".to_owned())
    );
}

/// A fake `sudo` that writes down its arguments and what it read, then does `then`.
fn sudo(name: &str, then: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = anybot_store::scratch::dir("server-tests", &format!("needs-sudo-{name}"));
    let (args, typed) = (dir.join("args.txt"), dir.join("typed.txt"));
    let sudo = dir.join("sudo");
    program(
        &sudo,
        &format!(
            "printf '%s\\n' \"$@\" > {}\ncat > {}\n{then}",
            args.display(),
            typed.display()
        ),
    );
    (sudo, args, typed)
}

fn lacking_packages() -> Outcome {
    Outcome {
        command: Some("sudo sh -c '/usr/bin/apt-get install -y chromium'".into()),
        failed: None,
    }
}

// FR-set-33: the password goes in on sudo's input, never where another program can read it
#[tokio::test]
async fn the_password_is_typed_into_sudo_and_the_packages_are_installed() {
    let (sudo, args, typed) = sudo("ok", "exit 0");
    let mut o = lacking_packages();
    assert!(o.finish_as_root(&sudo, Some("開門 hunter2")).await);
    assert_eq!(o, Outcome::default(), "nothing is left to do by hand");
    let args = std::fs::read_to_string(args).unwrap();
    let args: Vec<&str> = args.lines().collect();
    assert_eq!(args[..2], ["-S", "-k"], "an earlier sudo is never reused");
    assert_eq!(
        args[args.len() - 3..],
        ["/bin/sh", "-c", "/usr/bin/apt-get install -y chromium"]
    );
    assert!(!args.iter().any(|a| a.contains("hunter2")), "{args:?}");
    assert_eq!(std::fs::read_to_string(typed).unwrap(), "開門 hunter2\n");
}

// FR-set-33
#[tokio::test]
async fn a_wrong_password_is_said_and_the_command_can_still_be_copied() {
    let (sudo, ..) = sudo(
        "wrong",
        "echo 'Sorry, try again.' >&2\necho 'sudo: no password was provided' >&2\nexit 1",
    );
    let mut o = lacking_packages();
    assert!(!o.finish_as_root(&sudo, Some("nope")).await);
    assert_eq!(o, lacking_packages());
}

// FR-set-33
#[tokio::test]
async fn an_install_that_fails_as_administrator_keeps_the_reason_and_the_command() {
    let (broken, ..) = sudo("fail", "echo 'E: no such package' >&2\nexit 100");
    let mut o = lacking_packages();
    assert!(o.finish_as_root(&broken, Some("right")).await);
    assert_eq!(o.failed.as_deref(), Some("E: no such package"));
    assert!(o.root_line().is_some());
    // a computer without sudo
    let mut o = lacking_packages();
    assert!(
        o.finish_as_root(&broken.with_file_name("none"), Some("right"))
            .await
    );
    assert!(o.failed.is_some());
}

// FR-set-33
#[tokio::test]
async fn without_a_password_or_a_command_nothing_is_run_as_administrator() {
    let (sudo, args, _) = sudo("untouched", "exit 0");
    let mut o = lacking_packages();
    assert!(o.finish_as_root(&sudo, None).await);
    assert_eq!(o, lacking_packages());
    let mut brew = Outcome {
        command: Some("Homebrew (https://brew.sh) to install: chromium".into()),
        failed: None,
    };
    assert!(brew.finish_as_root(&sudo, Some("right")).await);
    assert!(brew.command.is_some() && !args.exists());
}
