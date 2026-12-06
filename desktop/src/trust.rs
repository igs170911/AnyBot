//! The host uses https with AnyBot's own root (#246) and this computer does not trust it yet:
//! fetch the root over plain http (the host allows that), show its fingerprint, and trust it with one button.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};
use tauri::Url;

use crate::catalog::{Lang, fill, text};
use crate::setup::{esc, frame};

/// What the root download is called next to `host.json`.
const FILE: &str = "AnyBot-root.cer";
/// A root certificate is about a kilobyte; anything this big is not one.
const MAX: u64 = 64 * 1024;

/// Which system's steps to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Mac,
    Linux,
}

impl Os {
    pub const fn this() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else {
            Self::Linux
        }
    }
}

/// The root download on the same host and port over plain http (served before https is trusted).
pub fn root_url(at: &Url) -> Option<Url> {
    let mut url = at.join("/anybot-root.cer").ok()?;
    let port = url.port_or_known_default();
    url.set_scheme("http").ok()?;
    url.set_port(port).ok()?;
    Some(url)
}

/// Download the root (DER) from `at`'s host.
pub fn fetch_root(at: &Url) -> Option<Vec<u8>> {
    let url = root_url(at)?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(5)))
        .build()
        .into();
    let res = agent.get(url.as_str()).call().ok()?;
    let mut der = Vec::new();
    res.into_body()
        .into_reader()
        .take(MAX)
        .read_to_end(&mut der)
        .ok()?;
    // DER starts with a SEQUENCE; an error page does not
    (der.first() == Some(&0x30)).then_some(der)
}

/// SHA-256 of the DER as `AB:CD:…`, the way the host's 「連線」 card shows it.
pub fn fingerprint(der: &[u8]) -> String {
    Sha256::digest(der)
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// Keep the root next to `host.json`, so the person can open it; returns where.
pub fn save_root(dir: &Path, der: &[u8]) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(FILE);
    std::fs::write(&path, der)?;
    Ok(path)
}

/// The saved root, if there is one.
pub fn saved_root(dir: &Path) -> Option<PathBuf> {
    let path = dir.join(FILE);
    path.is_file().then_some(path)
}

/// Hand the saved root to the system (on a Mac it opens 「鑰匙圈存取」 to add it).
pub fn open_root(path: &Path) -> std::io::Result<()> {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(path)
        .spawn()
        .map(drop)
}

/// The system command that makes this computer trust the root at `file`; it
/// asks for the computer's password itself (a system window, no terminal).
pub fn install_command(os: Os, file: &Path) -> (&'static str, Vec<String>) {
    let file = file.display().to_string();
    match os {
        // the login keychain, trusted as a root for this user
        Os::Mac => (
            "security",
            vec![
                "add-trusted-cert".into(),
                "-r".into(),
                "trustRoot".into(),
                file,
            ],
        ),
        Os::Linux => (
            "pkexec",
            vec!["trust".into(), "anchor".into(), "--store".into(), file],
        ),
    }
}

/// Run [`install_command`]; the error is what the system said.
pub fn install(os: Os, file: &Path) -> Result<(), String> {
    let (program, args) = install_command(os, file);
    let out = std::process::Command::new(program)
        .args(&args)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    Err(if said.is_empty() {
        format!("{program}: {}", out.status)
    } else {
        said
    })
}

/// The steps to trust the root by hand, shown when the button did not work.
fn by_hand(lang: Lang, os: Os, file: &Path) -> String {
    match os {
        Os::Mac => format!(
            "<form action=\"open-root\" method=\"get\"><button type=\"submit\" class=\"second\">{}</button></form>\
             <p>{}</p><p>{}</p>",
            esc(text(lang, "trust.open")),
            esc(text(lang, "trust.mac1")),
            esc(text(lang, "trust.mac2")),
        ),
        Os::Linux => format!(
            "<p>{}</p><code>sudo trust anchor --store '{}'</code>",
            esc(text(lang, "trust.linux")),
            esc(&file.display().to_string()),
        ),
    }
}

/// The page that says this computer does not trust the host's https yet: one
/// button trusts the root (the system asks for the password); `failed` is why
/// the last try did not work, and then the steps by hand are shown too.
pub fn page(
    lang: Lang,
    os: Os,
    at: &Url,
    root: Option<(&str, &Path)>,
    failed: Option<&str>,
) -> String {
    let address = at.as_str().trim_end_matches('/');
    let retry = format!("connect?address={}", esc(&encode(at.as_str())));
    let detail = root.map_or_else(
        || {
            format!(
                "<p class=\"error\">{}</p>",
                esc(text(lang, "trust.no_root"))
            )
        },
        |(fp, file)| {
            let manual = failed.map_or_else(String::new, |why| {
                format!(
                    "<p class=\"error\" role=\"alert\">{}</p>{}",
                    esc(&fill(lang, "trust.failed", &[("why", why)])),
                    by_hand(lang, os, file)
                )
            });
            format!(
                "<p>{}</p><code>{}</code><p class=\"small\">{}</p>\
                 <form action=\"trust\" method=\"get\">\
                 <input type=\"hidden\" name=\"address\" value=\"{}\">\
                 <button type=\"submit\">{}</button></form>\
                 <p class=\"small\">{}</p>{manual}",
                esc(text(lang, "trust.fingerprint")),
                esc(fp),
                esc(text(lang, "trust.compare")),
                esc(at.as_str()),
                esc(text(lang, "trust.install")),
                esc(text(lang, "trust.password")),
            )
        },
    );
    frame(
        lang,
        &format!(
            "<h1>{title}</h1><p>{lead}</p>{detail}\
             <p><a href=\"{retry}\">{again}</a> · <a href=\"/\">{other}</a></p>",
            title = esc(text(lang, "trust.title")),
            lead = esc(&fill(lang, "trust.lead", &[("address", address)])),
            again = esc(text(lang, "trust.retry")),
            other = esc(text(lang, "trust.other")),
        ),
    )
}

/// `s` as a form value (`%XX` for everything but letters, digits and `-._~`).
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
#[path = "trust_tests.rs"]
mod tests;
