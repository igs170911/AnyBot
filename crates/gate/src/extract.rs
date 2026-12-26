//! What a tool call is going to do, as actions the rules can be matched
//! against: a category, an action and a target.
//!
//! The contract tools follow:
//!
//! | tool | category / action | target comes from |
//! |---|---|---|
//! | `read_file`, `list_dir`, `search`, `send_file` | file / read | `args.path` (default: the work folder) |
//! | `edit_file` | file / write | `args.path` |
//! | `shell` | command / run, plus a file action for each path in it | `args.command` |
//! | a tool whose `category()` is `browser` | browser / `args.action` (default `open`) | `args.url` and `args.text` |
//! | a tool whose `category()` is `screen` | screen / `args.action` (`look` or `operate`); the tool asks itself with `args.judged` | `args.app`, with `args.text` and `args.title` |
//! | `vault_list` | secret / list | `args.kind`, or `*` |
//! | `ask_bot` | bot / ask | `args.bot` (the Bot's name) |
//! | a tool named `mcp__<server>__<tool>` | mcp / call | `<server>/<tool>` |
//! | `anybot` | anybot / `read`, `change` or `loosen` | `args.path`, without `/api` and the query |
//! | anything else | tool / run | the tool's name |
//!
//! Every action also carries the machine: `args.machine`, default `host`.

use std::path::Path;

use serde_json::Value;

use super::path::real_path;
use super::shell::{Segment, parse, program};

/// What a call is going to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    /// `file`, `command`, `browser`, `screen`, `mcp`, `attachment`, `secret`, `bot`, `anybot` or `tool`.
    pub category: &'static str,
    /// An action of the category.
    pub action: &'static str,
    /// A real path, a command line, a domain, an app or a name.
    pub target: String,
    /// For a command: its words, program first.
    pub words: Vec<String>,
    /// For a browser or screen step: the text on the button or field.
    pub text: String,
    /// For a screen step: the title of the window in front.
    pub title: String,
    /// Only a rule that blocks can say anything about it: a word of a
    /// command that may or may not be a file.
    pub block_only: bool,
    /// No rule may allow it: it is asked every time (a card being filled in,
    /// a login on a site it does not list). Rules that block or ask still count.
    pub each_time: bool,
    /// A login about to be filled in on a site that is not in its list
    /// (FR-sec-15): the card warns in red.
    pub phishing: bool,
    /// With no rule about it the call runs without asking: an MCP tool that says it only reads.
    /// A rule that blocks or asks still counts.
    pub quiet: bool,
}

impl Action {
    fn new(category: &'static str, action: &'static str, target: String) -> Self {
        Self {
            category,
            action,
            target,
            words: Vec::new(),
            text: String::new(),
            title: String::new(),
            block_only: false,
            each_time: false,
            phishing: false,
            quiet: false,
        }
    }
}

/// The actions of one call.
#[derive(Debug, Clone, Default)]
pub struct Extracted {
    /// What it does.
    pub actions: Vec<Action>,
    /// The machine it runs on.
    pub machine: String,
    /// Why it cannot be followed, as a code, if it cannot.
    pub unreadable: Option<&'static str>,
    /// The tool judges this call itself, later, with what only it can see
    /// (the real address of the tab, FR-sec-15): nothing to decide now.
    pub deferred: bool,
}

/// Where paths are resolved from.
pub struct Where<'a> {
    /// The home folder.
    pub home: &'a Path,
    /// The Bot's work folder.
    pub work: &'a Path,
    /// AnyBot's own data folder, closed in every mode.
    pub own: &'a Path,
}

impl Where<'_> {
    /// Whether the real path `target` is in AnyBot's own data folder.
    pub fn is_own(&self, target: &str) -> bool {
        let fold = anybot_tools::paths::CASE_INSENSITIVE_FS;
        anybot_tools::paths::inside(Path::new(target), self.own, fold)
    }

    /// Whether the real path `target` is in the skills' cache in AnyBot's own data folder.
    pub fn is_skills_cache(&self, target: &str) -> bool {
        let fold = anybot_tools::paths::CASE_INSENSITIVE_FS;
        let cache = self.own.join(anybot_tools::paths::SKILLS_CACHE);
        let path = Path::new(target);
        // a `..` left in a path that is not there yet could climb out of it
        let climbs = path
            .components()
            .any(|c| c == std::path::Component::ParentDir);
        !climbs && anybot_tools::paths::inside(path, &cache, fold)
    }
}

fn arg<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

fn file_action(action: &'static str, raw: &str, at: &Where<'_>) -> Action {
    let path = real_path(raw, at.home, at.work);
    Action::new("file", action, path)
}

/// The category's own action when `args.action` names a valid one.
/// The actions a rule of the `browser` category can name.
pub(crate) const BROWSER_ACTIONS: [&str; 8] = [
    "open", "read", "click", "type", "upload", "download", "eval", "submit",
];

/// The rule action the model's browser action counts as: looking is `read`,
/// putting text in is `type`, answering a dialog is `click`.
fn browser_action(args: &Value) -> &'static str {
    match arg(args, "action").unwrap_or("open") {
        "read" | "screenshot" | "tabs" | "wait" | "scroll" | "hover" | "sent" => "read",
        "click" | "dialog" => "click",
        "type" | "press" | "select" => "type",
        "upload" => "upload",
        "download" => "download",
        "eval" => "eval",
        "submit" => "submit",
        _ => "open",
    }
}

fn named(args: &Value, options: &[&'static str], default: &'static str) -> &'static str {
    let given = arg(args, "action");
    options
        .iter()
        .copied()
        .find(|o| Some(*o) == given)
        .unwrap_or(default)
}

/// The domain of a URL, lower case.
pub(super) fn domain_of(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    host.split(':').next().unwrap_or("").to_lowercase()
}

/// Filling a saved login, card or contact into a page, as the browser tool
/// asks about it with the tab's real address in `args.url` (FR-sec-13 to 16):
/// `args.kind` is what is filled and `args.listed` whether a login lists the
/// site. A card is asked every time, a login on an unlisted site is a
/// possible fake and is asked every time with a warning.
fn fill_action(args: &Value) -> Action {
    let mut a = Action::new("secret", "fill", domain_of(arg(args, "url").unwrap_or("")));
    let kind = arg(args, "kind").unwrap_or("login");
    a.phishing = kind == "login" && args.get("listed").and_then(Value::as_bool) != Some(true);
    a.each_time = a.phishing || kind == "card";
    a
}

/// A file the user attaches to a message, by name.
pub fn attachment(name: &str) -> Action {
    Action::new("attachment", "upload", name.to_owned())
}

/// A step of the browser; a post is asked about once, as a post, and a rule that blocks its button still blocks it.
fn browser_step(args: &Value, out: &mut Extracted) {
    let domain = domain_of(arg(args, "url").unwrap_or(""));
    let mut a = Action::new("browser", browser_action(args), domain);
    a.text = arg(args, "text").unwrap_or("").to_lowercase();
    if a.action == "submit" {
        let mut button = Action::new("browser", "click", a.target.clone());
        button.text.clone_from(&a.text);
        button.block_only = true;
        out.actions.push(button);
    }
    out.actions.push(a);
}

/// What a tool does as a whole, for deciding whether a rule hides it.
pub fn scope_of(tool: &str) -> (&'static str, &'static str) {
    match tool {
        "read_file" | "list_dir" | "search" | "send_file" => ("file", "read"),
        "edit_file" => ("file", "write"),
        "shell" => ("command", "run"),
        n if n.starts_with("mcp__") => ("mcp", "call"),
        "vault_list" => ("secret", "list"),
        "ask_bot" => ("bot", "ask"),
        "computer" => ("screen", "operate"),
        _ => ("tool", "run"),
    }
}

/// The actions of `tool` called with `args`.
pub fn extract(tool: &str, category: Option<&str>, args: &Value, at: &Where<'_>) -> Extracted {
    let machine = arg(args, "machine").unwrap_or("host").to_owned();
    let mut out = Extracted {
        machine,
        ..Extracted::default()
    };
    let path = arg(args, "path").unwrap_or(".");
    match (tool, category) {
        ("read_file" | "list_dir" | "search" | "send_file", _) => {
            out.actions.push(file_action("read", path, at));
        }
        ("edit_file", _) => out.actions.push(file_action("write", path, at)),
        ("shell", _) => command(arg(args, "command").unwrap_or(""), at, &mut out),
        (_, Some("secret")) => out.actions.push(fill_action(args)),
        // only a `type` is filled from the vault: the tool asks again with the real address
        (_, Some("browser"))
            if arg(args, "action") == Some("type") && args.get("secret").is_some() =>
        {
            out.deferred = true;
        }
        // a button named by a send word may be a post or not: the tool looks for words in a box and asks again with
        // the tab's address, as `submit` or as `click`
        (_, Some("browser"))
            if arg(args, "action") == Some("click")
                && args.get("url").is_none()
                && arg(args, "text").is_some_and(anybot_store::is_send_word) =>
        {
            out.deferred = true;
        }
        (_, Some("browser")) => {
            browser_step(args, &mut out);
        }
        // what the screen tool does is judged by the tool itself, once it has looked: the program,
        // the window and the text on the button are only known then (FR-scr-10, FR-scr-12)
        (_, Some("screen")) if args.get("judged").and_then(Value::as_bool) != Some(true) => {
            out.deferred = true;
        }
        (_, Some("screen")) => {
            let app = arg(args, "app").unwrap_or("*").to_lowercase();
            let action = named(args, &["look", "operate"], "operate");
            let mut a = Action::new("screen", action, app);
            a.text = arg(args, "text").unwrap_or("").to_lowercase();
            a.title = arg(args, "title").unwrap_or("").to_lowercase();
            out.actions.push(a);
        }
        ("vault_list", _) => {
            let kind = arg(args, "kind").unwrap_or("*").to_owned();
            out.actions.push(Action::new("secret", "list", kind));
        }
        ("ask_bot", _) => {
            let name = arg(args, "bot").unwrap_or("*").to_owned();
            out.actions.push(Action::new("bot", "ask", name));
        }
        // only deleting a workflow is asked about: the rest is seen on the canvas (FR-wf-21)
        ("workflow", _) if arg(args, "action") == Some("delete") => {
            let a = Action::new("tool", "run", "workflow:delete".to_owned());
            out.actions.push(a);
        }
        // changing AnyBot itself: the kind of change is worked out from the request
        ("anybot", _) => {
            let body = args.get("body").cloned().unwrap_or(Value::Null);
            let method = arg(args, "method").unwrap_or("GET");
            let raw = arg(args, "path").unwrap_or("/");
            let kind = super::anybot::classify(method, raw, &body);
            let mut a = Action::new("anybot", kind.action(), super::anybot::clean_path(raw));
            a.each_time = kind == super::anybot::Kind::Loosen;
            out.actions.push(a);
        }
        (name, _) if name.starts_with("mcp__") => {
            let rest = name.strip_prefix("mcp__").unwrap_or(name);
            let target = rest.replacen("__", "/", 1);
            let mut a = Action::new("mcp", "call", target);
            a.quiet = category == Some(anybot_tools::MCP_READ_ONLY);
            out.actions.push(a);
        }
        (name, _) => out
            .actions
            .push(Action::new("tool", "run", name.to_owned())),
    }
    out
}

/// Programs that only print or wait: their words are never files.
const NO_FILES: &[&str] = &[
    "echo", "printf", "true", "false", "date", "whoami", "uname", "pwd", "sleep",
];
/// Programs that remove what they are given.
const REMOVES: &[&str] = &[
    "rm",
    "rmdir",
    "unlink",
    "shred",
    "del",
    "erase",
    "rd",
    "ri",
    "remove-item",
];
/// Programs that change what they are given.
const WRITES: &[&str] = &[
    "mv",
    "cp",
    "touch",
    "mkdir",
    "tee",
    "sed",
    "ln",
    "chmod",
    "chown",
    "truncate",
    "install",
    "dd",
    "rsync",
    "scp",
    // PowerShell's
    "set-content",
    "add-content",
    "clear-content",
    "out-file",
    "new-item",
    "copy-item",
    "move-item",
    "rename-item",
    "sc",
    "ac",
    "clc",
    "ni",
    "ci",
    "copy",
    "cpi",
    "mi",
    "move",
    "ren",
    "rni",
    "xcopy",
    "robocopy",
];

fn command(line: &str, at: &Where<'_>, out: &mut Extracted) {
    // PowerShell escapes with a backtick: `\` there only stands in paths
    let parsed = parse(&anybot_core::slashed(line));
    out.unreadable = parsed.unreadable;
    if parsed.segments.is_empty() {
        out.unreadable.get_or_insert("empty");
    }
    for seg in &parsed.segments {
        segment(seg, at, out);
    }
}

/// A word that is a path for sure, not just maybe.
fn surely_path(w: &str) -> bool {
    w.starts_with(['/', '~'])
        || w.starts_with("./")
        || w.starts_with("../")
        || w == "."
        || w == ".."
        || (cfg!(windows) && w.as_bytes().get(1) == Some(&b':'))
}

/// Where output may go without writing a file.
fn not_a_file(w: &str) -> bool {
    matches!(w, "/dev/null" | "/dev/stdout" | "/dev/stderr" | "/dev/tty")
        || w.starts_with("/dev/fd/")
}

fn segment(seg: &Segment, at: &Where<'_>, out: &mut Extracted) {
    // `> file` writes it, with or without a command in front
    for w in seg.writes.iter().filter(|w| !not_a_file(w)) {
        out.actions.push(file_action("write", w, at));
    }
    if seg.words.is_empty() {
        return;
    }
    let prog = program(&seg.words).to_owned();
    let mut words = seg.words.clone();
    words[0] = prog.clone();
    let mut a = Action::new("command", "run", words.join(" "));
    a.words = words;
    out.actions.push(a);
    if NO_FILES.contains(&prog.as_str()) {
        return;
    }
    // names without regard to case, as Windows runs them: `Remove-Item`, `DEL`
    let lower = prog.to_lowercase();
    let kind = if REMOVES.contains(&lower.as_str()) {
        "delete"
    } else if WRITES.contains(&lower.as_str()) {
        "write"
    } else {
        "read"
    };
    for w in seg.words.iter().skip(1).filter(|w| !w.starts_with('-')) {
        let mut f = file_action(kind, w, at);
        f.block_only = !surely_path(w);
        out.actions.push(f);
    }
}

#[cfg(test)]
mod tests;
