//! Unified capability bundles: one high-level control per Bot domain
//! (`files`, `browser`, `screen`, `manage`) that expands deterministically into
//! both the `bot.tools.*` switch and the matching permission rules so changing
//! A never leaves related permission B missing or contradictory.

mod inspect;

pub use inspect::{CapabilityMismatch, CapabilityState, RuleSnap, inspect, is_wild_delete_ask};

/// Read-only shell commands allowed at `files:read` and above (matches the
/// historic `@readonly` default bundle).
pub const READONLY_COMMANDS: &[&str] = &[
    "ls",
    "cat",
    "head",
    "tail",
    "wc",
    "grep",
    "find",
    "pwd",
    "git status",
    "git log",
    "git diff",
    "echo",
    "date",
    "whoami",
    "uname",
    "stat",
    "file",
    "du",
    "df",
    "tree",
    "sort",
    "uniq",
    "which",
    "diff",
];

/// Safe local build, test, and version-control commands added at `files:develop`.
/// Destructive or whole-line-only commands (`rm`, `sudo`, `git push`, `curl`,
/// shells, interpreters) stay excluded and still require explicit approval.
pub const DEVELOP_COMMANDS: &[&str] = &[
    "mkdir",
    "touch",
    "cp",
    "git add",
    "git commit",
    "git checkout",
    "git branch",
    "git switch",
    "git stash",
    "git fetch",
    "cargo",
    "npm",
    "pnpm",
    "yarn",
    "make",
    "pytest",
    "go",
    "rustc",
    "tsc",
    "vitest",
    "biome",
    "rg",
    "fd",
];

/// The four user-facing Bot capability bundles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CapabilityId {
    /// Files, work folder, and local shell commands.
    Files,
    /// Web browser navigation and interaction.
    Browser,
    /// Desktop screen observation and interaction.
    Screen,
    /// Managing AnyBot itself via the `anybot` tool.
    Manage,
}

impl CapabilityId {
    /// Every capability bundle in display order.
    pub const ALL: [Self; 4] = [Self::Files, Self::Browser, Self::Screen, Self::Manage];

    /// Wire identifier used by the API and UI.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Files => "files",
            Self::Browser => "browser",
            Self::Screen => "screen",
            Self::Manage => "manage",
        }
    }

    /// Parse from wire identifier.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "files" => Some(Self::Files),
            "browser" => Some(Self::Browser),
            "screen" => Some(Self::Screen),
            "manage" => Some(Self::Manage),
            _ => None,
        }
    }

    /// Backing `bot.tools.*` setting key.
    #[must_use]
    pub const fn setting_key(self) -> &'static str {
        match self {
            Self::Files => "bot.tools.files",
            Self::Browser => "bot.tools.browser",
            Self::Screen => "bot.tools.screen",
            Self::Manage => "bot.tools.manage",
        }
    }

    /// Note tag written on rules managed by this capability bundle.
    #[must_use]
    pub const fn rule_note(self) -> &'static str {
        match self {
            Self::Files => "@cap_files",
            Self::Browser => "@cap_browser",
            Self::Screen => "@cap_screen",
            Self::Manage => "@cap_manage",
        }
    }

    /// Historic default-template rule notes superseded when this bundle is applied.
    #[must_use]
    pub const fn managed_notes(self) -> &'static [&'static str] {
        match self {
            Self::Files => &["@cap_files", "@workdir", "@readonly"],
            Self::Browser => &["@cap_browser", "@public_web"],
            Self::Screen => &["@cap_screen", "@screen_look"],
            Self::Manage => &["@cap_manage"],
        }
    }

    /// Rule categories owned by this capability bundle.
    #[must_use]
    pub const fn categories(self) -> &'static [&'static str] {
        match self {
            Self::Files => &["file", "command"],
            Self::Browser => &["browser"],
            Self::Screen => &["screen"],
            Self::Manage => &[],
        }
    }

    /// Ordered levels valid for this capability bundle.
    #[must_use]
    pub const fn levels(self) -> &'static [CapabilityLevel] {
        match self {
            Self::Files => &[
                CapabilityLevel::Off,
                CapabilityLevel::Read,
                CapabilityLevel::Workspace,
                CapabilityLevel::Develop,
            ],
            Self::Browser => &[
                CapabilityLevel::Off,
                CapabilityLevel::Read,
                CapabilityLevel::Interact,
            ],
            Self::Screen => &[
                CapabilityLevel::Off,
                CapabilityLevel::Look,
                CapabilityLevel::Operate,
            ],
            Self::Manage => &[CapabilityLevel::Off, CapabilityLevel::On],
        }
    }

    /// Whether `level` is valid for this capability bundle.
    #[must_use]
    pub fn accepts(self, level: CapabilityLevel) -> bool {
        self.levels().contains(&level)
    }
}

/// Level within a capability bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CapabilityLevel {
    /// Tool disabled and managed allow rules cleared.
    Off,
    /// Read-only access (workspace read + read-only commands, or browser open/read).
    Read,
    /// Workspace read, write, and delete plus read-only commands.
    Workspace,
    /// Workspace read, write, and delete plus safe local build/test/git commands.
    Develop,
    /// Browser open, read, click, and type (red-line `@payment` ask stays active).
    Interact,
    /// Screen observation (`look`) only.
    Look,
    /// Screen observation and interaction (`@own_web` block and `@payment` ask stay active).
    Operate,
    /// Enabled (for binary capabilities such as `manage`).
    On,
}

impl CapabilityLevel {
    /// Wire identifier used by the API and UI.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Read => "read",
            Self::Workspace => "workspace",
            Self::Develop => "develop",
            Self::Interact => "interact",
            Self::Look => "look",
            Self::Operate => "operate",
            Self::On => "on",
        }
    }

    /// Parse from wire identifier.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "off" => Some(Self::Off),
            "read" => Some(Self::Read),
            "workspace" => Some(Self::Workspace),
            "develop" => Some(Self::Develop),
            "interact" => Some(Self::Interact),
            "look" => Some(Self::Look),
            "operate" => Some(Self::Operate),
            "on" => Some(Self::On),
            _ => None,
        }
    }

    /// Whether the underlying `bot.tools.*` switch should be enabled.
    #[must_use]
    pub const fn tool_enabled(self) -> bool {
        !matches!(self, Self::Off)
    }
}

/// One permission rule emitted by a capability bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagedRule {
    /// Gate rule category (`file`, `command`, `browser`, `screen`).
    pub category: &'static str,
    /// Gate rule action (`read`, `write`, `delete`, `run`, `open`, `click`, `type`, `look`, `operate`).
    pub action: &'static str,
    /// Target pattern or command prefix.
    pub target: &'static str,
    /// Rule decision (`allow`).
    pub result: &'static str,
    /// Bundle tag (`@cap:*`).
    pub note: &'static str,
}

/// Atomic plan for applying `(id, level)` to a Bot's settings and rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityPlan {
    /// Capability being updated.
    pub id: CapabilityId,
    /// Target level.
    pub level: CapabilityLevel,
    /// `bot.tools.*` setting key to update.
    pub setting_key: &'static str,
    /// Desired value of `bot.tools.*`.
    pub tool_enabled: bool,
    /// Managed `allow` rule notes within `categories` to replace.
    pub replace_notes: &'static [&'static str],
    /// Rule categories scoped by `replace_notes`.
    pub categories: &'static [&'static str],
    /// For `Files`: `Some(true)` disables the default wildcard `ask file delete **`
    /// so workspace delete rules take effect (outside-workspace deletes still ask
    /// by default because unmatched actions always ask); `Some(false)` re-enables it.
    pub disable_wild_delete_ask: Option<bool>,
    /// Replacement allow rules to insert.
    pub rules: Vec<ManagedRule>,
}

/// Build the atomic plan for `(id, level)`. Returns `None` if `level` does not
/// belong to `id`.
#[must_use]
pub fn plan_for(id: CapabilityId, level: CapabilityLevel) -> Option<CapabilityPlan> {
    if !id.accepts(level) {
        return None;
    }
    let note = id.rule_note();
    let allow = |category, action, target| ManagedRule {
        category,
        action,
        target,
        result: "allow",
        note,
    };
    let mut rules = Vec::new();
    match (id, level) {
        (_, CapabilityLevel::Off) | (CapabilityId::Manage, CapabilityLevel::On) => {}
        (CapabilityId::Files, CapabilityLevel::Read) => {
            rules.push(allow("file", "read", "{workdir}/**"));
            rules.extend(READONLY_COMMANDS.iter().map(|c| allow("command", "run", c)));
        }
        (CapabilityId::Files, CapabilityLevel::Workspace) => {
            rules.push(allow("file", "read", "{workdir}/**"));
            rules.push(allow("file", "write", "{workdir}/**"));
            rules.push(allow("file", "delete", "{workdir}/**"));
            rules.extend(READONLY_COMMANDS.iter().map(|c| allow("command", "run", c)));
        }
        (CapabilityId::Files, CapabilityLevel::Develop) => {
            rules.push(allow("file", "read", "{workdir}/**"));
            rules.push(allow("file", "write", "{workdir}/**"));
            rules.push(allow("file", "delete", "{workdir}/**"));
            rules.extend(READONLY_COMMANDS.iter().map(|c| allow("command", "run", c)));
            rules.extend(DEVELOP_COMMANDS.iter().map(|c| allow("command", "run", c)));
        }
        (CapabilityId::Browser, CapabilityLevel::Read) => {
            rules.push(allow("browser", "open", "*"));
            rules.push(allow("browser", "read", "*"));
        }
        (CapabilityId::Browser, CapabilityLevel::Interact) => {
            rules.push(allow("browser", "open", "*"));
            rules.push(allow("browser", "read", "*"));
            rules.push(allow("browser", "click", "*"));
            rules.push(allow("browser", "type", "*"));
        }
        (CapabilityId::Screen, CapabilityLevel::Look) => {
            rules.push(allow("screen", "look", "*"));
        }
        (CapabilityId::Screen, CapabilityLevel::Operate) => {
            rules.push(allow("screen", "look", "*"));
            rules.push(allow("screen", "operate", "*"));
        }
        _ => return None,
    }
    let disable_wild_delete_ask = match id {
        CapabilityId::Files => Some(matches!(
            level,
            CapabilityLevel::Workspace | CapabilityLevel::Develop
        )),
        _ => None,
    };
    Some(CapabilityPlan {
        id,
        level,
        setting_key: id.setting_key(),
        tool_enabled: level.tool_enabled(),
        replace_notes: id.managed_notes(),
        categories: id.categories(),
        disable_wild_delete_ask,
        rules,
    })
}

#[cfg(test)]
#[path = "capabilities/tests.rs"]
mod tests;
