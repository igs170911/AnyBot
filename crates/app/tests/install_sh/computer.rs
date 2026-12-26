//! The fake computer `install.sh` is tried on.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub struct Fake {
    pub script: PathBuf,
    pub root: PathBuf,
    pub home: PathBuf,
    pub data: PathBuf,
    pub calls: PathBuf,
}

pub fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../install.sh")
}

pub fn write_program(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!("#!/bin/sh\n{text}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

impl Fake {
    /// A Debian-like computer without a desktop: apt (which knows `chromium-browser`, not `chromium`), sudo and Python 3.12.
    pub fn debian(name: &str) -> Self {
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

    pub fn run(&self, args: &[&str]) -> Output {
        Command::new("sh")
            .arg(&self.script)
            // no Node.js from the network unless a test gives one (the last one given counts)
            .args(["--node-from", "file:///nowhere"])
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
    pub fn id_bin(&self) -> PathBuf {
        let bin = self.script.with_file_name("id-bin");
        write_program(
            &bin.join("id"),
            "[ \"$*\" = -u ] && { echo 1000; exit 0; }\nexec /usr/bin/id \"$@\"",
        );
        bin
    }

    pub fn calls(&self) -> String {
        std::fs::read_to_string(&self.calls).unwrap_or_default()
    }

    pub fn plant(&self, path: &str) {
        write_program(&self.root.join(path), "");
    }

    pub fn plant_node(&self, version: &str) {
        let node = self.root.join("usr/bin/node");
        write_program(&node, &format!("echo {version}"));
        self.plant("usr/bin/npx");
    }

    /// A program to install that, as the real one does, tells the PATH it would run with.
    pub fn anybot(&self) -> String {
        let bin = self.root.join("anybot");
        let agents = self.home.join(".opencode/bin");
        write_program(&bin, &format!("echo {}", agents.display()));
        bin.display().to_string()
    }
}

pub fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}
