//! What AnyBot needs on a computer besides itself (FR-set-32): the one list the
//! startup check, the 「這台電腦」 card and `install.sh` all read. No IO.

mod shell;

pub use shell::{SHELL_BEGIN, SHELL_END, shell_block, with_shell_block};

/// How a need is told to be there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Find {
    /// A program called one of `names` in one of `dirs` (`~/` is the home
    /// folder), or one of the full paths in `mac` (Mac apps).
    Program {
        names: &'static [&'static str],
        dirs: &'static [&'static str],
        mac: &'static [&'static str],
    },
    /// A font file whose name holds one of `words`, anywhere under `dirs`.
    Font {
        words: &'static [&'static str],
        dirs: &'static [&'static str],
    },
    /// A Python 3 of at least `min` that can make a virtual environment.
    Python {
        names: &'static [&'static str],
        dirs: &'static [&'static str],
        min: (u32, u32),
    },
    /// A Node.js of at least the major version `min` with its `npx`, in one of
    /// `dirs` (best first) or on the PATH; else AnyBot brings one into [`NODE_DIR`].
    Node {
        dirs: &'static [&'static str],
        min: u32,
    },
    /// Python packages for skill scripts, in [`PYTHON_DIR`] under the home
    /// folder: `modules` are the folders `pip` packages put there.
    PythonLibs {
        modules: &'static [&'static str],
        pip: &'static [&'static str],
    },
    /// Brought by AnyBot itself and fetched when first used (FR-scr-21); its
    /// state comes from the screen tool.
    Bundled,
    /// A bubblewrap ([`BWRAP`]) that can make its sandbox as the person: the
    /// external agents' own commands run in it (Codex). Ubuntu 23.10 and newer
    /// refuse it until an AppArmor rule lets `bwrap` make user namespaces;
    /// 「安裝」 puts the package and that rule in with the computer's password.
    Sandbox,
}

/// One thing AnyBot needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeedDef {
    /// Stable code; the web names it `needs.<id>`.
    pub id: &'static str,
    /// Systems it is needed on (`std::env::consts::OS` values).
    pub on: &'static [&'static str],
    /// Only needed where there is a desktop (the screen tool).
    pub desktop_only: bool,
    pub find: Find,
    /// System packages by package manager; `a|b` takes the first one the
    /// manager knows, `cask:` is a Homebrew cask. None: nothing to install with
    /// a package manager.
    pub packages: &'static [(&'static str, &'static str)],
}

/// Where the skills' Python packages go, under the home folder: in the folder
/// AnyBot gives its Bots, which commands can read (AnyBot's data folder is
/// closed to every command, NFR-bot-3).
pub const PYTHON_DIR: &str = "AnyBot/.tools/python";

/// Where AnyBot puts a Node.js of its own, under the home folder; `scripts/native/anybot-run` looks there first.
pub const NODE_DIR: &str = "AnyBot/.tools/node";
/// In it on Windows: `npx` with this Node.js on its PATH.
pub const NODE_NPX_CMD: &str = "anybot-npx.cmd";

/// The package managers known, in the order they are looked for.
pub const MANAGERS: &[&str] = &["apt-get", "dnf", "yum", "pacman", "zypper", "apk", "brew"];

/// Folders programs live in; no environment variable is read, so these are the usual places.
const BIN: &[&str] = &[
    "/usr/bin",
    "/usr/local/bin",
    "/bin",
    "/snap/bin",
    "/opt/homebrew/bin",
    "~/.local/bin",
];

const LINUX: &[&str] = &["linux"];
const BOTH: &[&str] = &["linux", "macos"];
const ALL: &[&str] = &["linux", "macos", "windows"];

/// The system's own browsers a Bot may use when the machine has no Chromium family one (#665):
/// not needs (nothing is missing without them), only looked for with the same rules.
pub const FIREFOX: Find = Find::Program {
    names: &["firefox", "firefox-esr"],
    dirs: &[
        "/usr/bin",
        "/usr/local/bin",
        "/usr/lib/firefox",
        "/snap/bin",
        "/opt/homebrew/bin",
        "/var/lib/flatpak/exports/bin",
        "~/.local/share/flatpak/exports/bin",
        "~/.local/bin",
    ],
    mac: &[
        "/Applications/Firefox.app/Contents/MacOS/firefox",
        "~/Applications/Firefox.app/Contents/MacOS/firefox",
    ],
};

/// The Chromium-family browsers of Windows; every Windows has Edge, so nothing is ever missing.
pub const WINDOWS_BROWSER: Find = Find::Program {
    names: &[
        "Google/Chrome/Application/chrome.exe",
        "Microsoft/Edge/Application/msedge.exe",
    ],
    dirs: &["/Program Files", "/Program Files (x86)", "~/AppData/Local"],
    mac: &[],
};

/// Safari's own WebDriver, built into every Mac.
pub const SAFARI_DRIVER: Find = Find::Program {
    names: &["safaridriver"],
    dirs: &["/usr/bin"],
    mac: &[],
};

/// The small window manager a Bot's own desktop runs when this computer has it (#own-desk): it keeps the program
/// opened last in front and says which one that is. Not a need of its own: it comes in the same package line as
/// [`NEEDS`]' `own_desktop`, and a desktop without it still works, with its windows unmanaged.
pub const DESK_WM: Find = Find::Program {
    names: &["openbox"],
    dirs: BIN,
    mac: &[],
};

/// The sandbox program of [`Find::Sandbox`].
pub const BWRAP: Find = Find::Program {
    names: &["bwrap"],
    dirs: BIN,
    mac: &[],
};

/// The list. Its order is the order shown.
pub const NEEDS: &[NeedDef] = &[
    NeedDef {
        id: "browser",
        on: BOTH,
        desktop_only: false,
        find: Find::Program {
            // best first: Chromium, Chrome, Edge (FR-br-1); then any other Chromium-family browser
            names: &[
                "chromium",
                "chromium-browser",
                "google-chrome",
                "google-chrome-stable",
                "chrome",
                "microsoft-edge",
                "microsoft-edge-stable",
                // the same engine under other names, so whatever is there is used
                "google-chrome-beta",
                "google-chrome-unstable",
                "microsoft-edge-beta",
                "microsoft-edge-dev",
                "brave",
                "brave-browser",
                "vivaldi",
                "vivaldi-stable",
                "opera",
            ],
            dirs: &[
                "/usr/bin",
                "/usr/local/bin",
                "/bin",
                "/snap/bin",
                "/opt/homebrew/bin",
                "/opt/google/chrome",
                "/opt/microsoft/msedge",
                "/opt/brave.com/brave",
                "/opt/vivaldi",
                "/var/lib/flatpak/exports/bin",
                "~/.local/share/flatpak/exports/bin",
                "~/.local/bin",
            ],
            mac: &[
                "/Applications/Chromium.app/Contents/MacOS/Chromium",
                "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
                "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
                "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
                "/Applications/Vivaldi.app/Contents/MacOS/Vivaldi",
                "/Applications/Opera.app/Contents/MacOS/Opera",
                "/Applications/Google Chrome Beta.app/Contents/MacOS/Google Chrome Beta",
                "/Applications/Google Chrome Canary.app/Contents/MacOS/Google Chrome Canary",
                "/Applications/Microsoft Edge Beta.app/Contents/MacOS/Microsoft Edge Beta",
                "~/Applications/Chromium.app/Contents/MacOS/Chromium",
                "~/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
                "~/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
                "~/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
                "~/Applications/Vivaldi.app/Contents/MacOS/Vivaldi",
                "~/Applications/Opera.app/Contents/MacOS/Opera",
                "~/Applications/Google Chrome Beta.app/Contents/MacOS/Google Chrome Beta",
                "~/Applications/Google Chrome Canary.app/Contents/MacOS/Google Chrome Canary",
                "~/Applications/Microsoft Edge Beta.app/Contents/MacOS/Microsoft Edge Beta",
            ],
        },
        packages: &[
            ("apt-get", "chromium|chromium-browser"),
            ("dnf", "chromium"),
            ("yum", "chromium"),
            ("pacman", "chromium"),
            ("zypper", "chromium"),
            ("apk", "chromium"),
            ("brew", "cask:google-chrome"),
        ],
    },
    NeedDef {
        id: "libreoffice",
        on: BOTH,
        desktop_only: false,
        find: Find::Program {
            names: &["soffice", "libreoffice"],
            dirs: &[
                "/usr/bin",
                "/usr/local/bin",
                "/bin",
                "/snap/bin",
                "/opt/homebrew/bin",
                "/usr/lib/libreoffice/program",
                "/opt/libreoffice/program",
            ],
            mac: &["/Applications/LibreOffice.app/Contents/MacOS/soffice"],
        },
        packages: &[
            ("apt-get", "libreoffice-impress libreoffice-writer"),
            ("dnf", "libreoffice-impress libreoffice-writer"),
            ("yum", "libreoffice-impress libreoffice-writer"),
            ("pacman", "libreoffice-fresh"),
            ("zypper", "libreoffice-impress libreoffice-writer"),
            ("apk", "libreoffice"),
            ("brew", "cask:libreoffice"),
        ],
    },
    NeedDef {
        id: "cjk_font",
        // a Mac has Chinese fonts of its own
        on: LINUX,
        desktop_only: false,
        find: Find::Font {
            words: &[
                "NotoSansCJK",
                "NotoSerifCJK",
                "NotoSansTC",
                "SourceHanSans",
                "wqy-",
                "DroidSansFallback",
            ],
            dirs: &[
                "/usr/share/fonts",
                "/usr/local/share/fonts",
                "~/.local/share/fonts",
                "~/.fonts",
            ],
        },
        packages: &[
            ("apt-get", "fonts-noto-cjk"),
            (
                "dnf",
                "google-noto-sans-cjk-fonts|google-noto-sans-cjk-ttc-fonts",
            ),
            (
                "yum",
                "google-noto-sans-cjk-fonts|google-noto-sans-cjk-ttc-fonts",
            ),
            ("pacman", "noto-fonts-cjk"),
            ("zypper", "noto-sans-cjk-fonts"),
            ("apk", "font-noto-cjk"),
        ],
    },
    NeedDef {
        id: "atspi",
        on: LINUX,
        desktop_only: true,
        find: Find::Program {
            names: &["at-spi-bus-launcher"],
            dirs: &[
                "/usr/libexec",
                "/usr/lib/at-spi2-core",
                "/usr/libexec/at-spi2-core",
                "/usr/lib",
            ],
            mac: &[],
        },
        packages: &[
            ("apt-get", "at-spi2-core"),
            ("dnf", "at-spi2-core"),
            ("yum", "at-spi2-core"),
            ("pacman", "at-spi2-core"),
            ("zypper", "at-spi2-core"),
            ("apk", "at-spi2-core"),
        ],
    },
    NeedDef {
        id: "python",
        on: BOTH,
        desktop_only: false,
        find: Find::Python {
            names: &["python3"],
            dirs: BIN,
            min: (3, 9),
        },
        packages: &[
            ("apt-get", "python3 python3-venv"),
            ("dnf", "python3"),
            ("yum", "python3"),
            ("pacman", "python"),
            ("zypper", "python3"),
            ("apk", "python3"),
            ("brew", "python"),
        ],
    },
    NeedDef {
        id: "python_libs",
        on: BOTH,
        desktop_only: false,
        find: Find::PythonLibs {
            modules: &["pypdf", "pdfplumber", "openpyxl", "docx", "pptx"],
            pip: &[
                "pypdf",
                "pdfplumber",
                "openpyxl",
                "python-docx",
                "python-pptx",
            ],
        },
        packages: &[],
    },
    NeedDef {
        // a desktop of its own for a Bot while another uses the person's (Linux only: a Mac has one pointer)
        id: "own_desktop",
        on: LINUX,
        desktop_only: true,
        find: Find::Program {
            names: &["Xvfb"],
            dirs: BIN,
            mac: &[],
        },
        packages: &[
            ("apt-get", "xvfb openbox"),
            ("dnf", "xorg-x11-server-Xvfb openbox"),
            ("yum", "xorg-x11-server-Xvfb openbox"),
            ("pacman", "xorg-server-xvfb openbox"),
            ("zypper", "xorg-x11-server-Xvfb openbox"),
            ("apk", "xvfb openbox"),
        ],
    },
    NeedDef {
        // the sandbox the external agents run their own commands in (Codex): without it they can run none
        id: "agent_sandbox",
        on: LINUX,
        desktop_only: false,
        find: Find::Sandbox,
        packages: &[
            ("apt-get", "bubblewrap"),
            ("dnf", "bubblewrap"),
            ("yum", "bubblewrap"),
            ("pacman", "bubblewrap"),
            ("zypper", "bubblewrap"),
            ("apk", "bubblewrap"),
        ],
    },
    NeedDef {
        // what connects Claude Code and Codex runs on it; most systems' own package is too old
        id: "node",
        on: ALL,
        desktop_only: false,
        find: Find::Node {
            dirs: &[
                "~/AnyBot/.tools/node/bin",
                "/usr/bin",
                "/usr/local/bin",
                "/opt/homebrew/bin",
            ],
            min: 22,
        },
        // elsewhere AnyBot brings its own; the published Node.js does not run on Alpine (musl)
        packages: &[("apk", "nodejs npm")],
    },
    NeedDef {
        id: "screen_driver",
        on: BOTH,
        desktop_only: true,
        find: Find::Bundled,
        packages: &[],
    },
];

impl NeedDef {
    /// Whether this is needed on `os`, with or without a desktop.
    pub fn applies(&self, os: &str, desktop: bool) -> bool {
        self.on.contains(&os) && (desktop || !self.desktop_only)
    }

    /// The packages `manager` installs it with, if any.
    pub fn packages_for(&self, manager: &str) -> Option<&'static str> {
        self.packages
            .iter()
            .find(|(m, _)| *m == manager)
            .map(|(_, p)| *p)
    }
}

/// The needs of a computer: its system and whether it has a desktop.
pub fn needs_for(os: &str, desktop: bool) -> impl Iterator<Item = &'static NeedDef> + use<'_> {
    NEEDS.iter().filter(move |n| n.applies(os, desktop))
}

/// One by its code.
pub fn need(id: &str) -> Option<&'static NeedDef> {
    NEEDS.iter().find(|n| n.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-set-32
    #[test]
    fn the_list_has_what_the_spec_names_once_each() {
        for id in [
            "browser",
            "libreoffice",
            "cjk_font",
            "atspi",
            "python",
            "python_libs",
            "own_desktop",
            "agent_sandbox",
            "node",
            "screen_driver",
        ] {
            assert_eq!(NEEDS.iter().filter(|n| n.id == id).count(), 1, "{id}");
        }
        // every package line names a known manager
        for n in NEEDS {
            for (m, p) in n.packages {
                assert!(MANAGERS.contains(m), "{} {m}", n.id);
                assert!(!p.trim().is_empty());
            }
        }
    }

    // FR-set-32
    #[test]
    fn what_is_needed_depends_on_the_system_and_the_desktop() {
        let ids = |os, desk| needs_for(os, desk).map(|n| n.id).collect::<Vec<_>>();
        let linux_server = ids("linux", false);
        assert!(linux_server.contains(&"cjk_font"));
        assert!(!linux_server.contains(&"atspi"));
        assert!(!linux_server.contains(&"screen_driver"));
        assert!(ids("linux", true).contains(&"atspi"));
        assert!(ids("linux", true).contains(&"own_desktop"));
        assert!(!linux_server.contains(&"own_desktop"));
        assert!(linux_server.contains(&"agent_sandbox"));
        let mac = ids("macos", true);
        assert!(
            !mac.contains(&"cjk_font") && !mac.contains(&"atspi") && !mac.contains(&"own_desktop")
        );
        assert!(!mac.contains(&"agent_sandbox"));
        assert!(mac.contains(&"screen_driver"));
        assert_eq!(ids("windows", true), ["node"]);
    }

    #[test]
    fn packages_are_looked_up_by_manager() {
        let b = need("browser").unwrap();
        assert_eq!(b.packages_for("pacman"), Some("chromium"));
        assert_eq!(b.packages_for("brew"), Some("cask:google-chrome"));
        assert_eq!(need("python_libs").unwrap().packages_for("apt-get"), None);
        assert!(need("nope").is_none());
    }
}
