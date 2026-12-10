//! The shell's one page (served on `anybot://localhost/`): ask for the host, try it, remember it.

use std::path::Path;

use tauri::Url;

use crate::catalog::{Lang, fill, text};
use crate::host;
use crate::local;
use crate::probe::{Probe, probe};
use crate::trust;

const CSS: &str = include_str!("setup.css");

/// What the shell's page answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// Show this page.
    Page(String),
    /// The host is ready: open it.
    Go(Url),
}

/// Escape text for HTML.
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A whole page in `lang` around `body`.
pub fn frame(lang: Lang, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>AnyBot</title><style>{CSS}</style></head><body><main>{body}</main></body></html>",
        lang.html()
    )
}

/// The form: the address box (filled with `value`) and, under it, `message` if any.
pub fn ask(lang: Lang, value: &str, message: Option<&str>) -> String {
    ask_with(lang, value, message, beside().is_some())
}

/// [`ask`]; with the host program beside the shell (`local`), first the choice
/// 「用這台電腦」, then 「連到別台」 with the address box.
pub fn ask_with(lang: Lang, value: &str, message: Option<&str>, local: bool) -> String {
    let note = message.map_or_else(String::new, |m| {
        format!("<p class=\"error\" role=\"alert\">{}</p>", esc(m))
    });
    let form = format!(
        "<form action=\"connect\" method=\"get\">\
         <label>{label}<input name=\"address\" value=\"{value}\" placeholder=\"{ph}\" \
         required autocapitalize=\"off\" spellcheck=\"false\"{focus}></label>\
         <button type=\"submit\"{kind}>{go}</button></form>",
        label = esc(text(lang, "setup.address")),
        value = esc(value),
        ph = esc(text(lang, "setup.placeholder")),
        go = esc(text(lang, "setup.connect")),
        focus = if local { "" } else { " autofocus" },
        kind = if local { " class=\"second\"" } else { "" },
    );
    let body = if local {
        format!(
            "<h1>{title}</h1>{note}\
             <section><h2>{here}</h2><p>{here_lead}</p>\
             <a class=\"button\" href=\"local\">{here_go}</a></section>\
             <section><h2>{other}</h2><p>{other_lead}</p>{form}</section>",
            title = esc(text(lang, "setup.choose")),
            here = esc(text(lang, "setup.local")),
            here_lead = esc(text(lang, "setup.local_lead")),
            here_go = esc(text(lang, "setup.local_go")),
            other = esc(text(lang, "setup.other")),
            other_lead = esc(text(lang, "setup.lead")),
        )
    } else {
        format!(
            "<h1>{title}</h1><p>{lead}</p>{form}{note}",
            title = esc(text(lang, "setup.title")),
            lead = esc(text(lang, "setup.lead")),
        )
    };
    frame(lang, &body)
}

/// The `address` field of a form submission (`a=b&address=…`).
pub fn field(query: &str, name: &str) -> Option<String> {
    let url = Url::parse(&format!("anybot://localhost/?{query}")).ok()?;
    url.query_pairs()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
}

/// The form was sent: try the address; remember it in `dir` when it is an AnyBot.
pub fn connect(lang: Lang, dir: &Path, query: &str) -> Reply {
    let typed = field(query, "address").unwrap_or_default();
    if typed.trim().is_empty() {
        return Reply::Page(ask(lang, "", Some(text(lang, "setup.empty"))));
    }
    let Some(url) = host::normalize(&typed) else {
        let why = fill(lang, "setup.bad", &[("address", typed.trim())]);
        return Reply::Page(ask(lang, &typed, Some(&why)));
    };
    answer(lang, dir, &typed, &url, probe(&url))
}

/// The shell starts: open the remembered host (this computer's is started
/// again from the program beside the shell when it is not running); with none
/// remembered, ask: this computer or another one.
pub fn start(lang: Lang, dir: &Path) -> Reply {
    start_with(lang, dir, local::here().as_ref(), beside().as_deref())
}

/// 「用這台電腦」: open (and start if needed) the AnyBot on this computer.
pub fn use_local(lang: Lang, dir: &Path) -> Reply {
    use_local_with(lang, dir, local::here().as_ref(), beside().as_deref())
}

fn beside() -> Option<std::path::PathBuf> {
    local::host_beside(&std::env::current_exe().ok()?)
}

/// [`start`], with this computer's AnyBot at `here` and its program `exe`.
pub fn start_with(lang: Lang, dir: &Path, here: Option<&Url>, exe: Option<&Path>) -> Reply {
    match host::load(dir) {
        // this computer's AnyBot, chosen before: started again if it is not running
        Some(url) if here.is_some_and(|h| same_machine(h, &url)) => {
            use_local_with(lang, dir, here, exe)
        }
        Some(url) => answer(lang, dir, url.as_str(), &url, probe(&url)),
        // the first start: this computer or another one, the person chooses
        None => Reply::Page(ask_with(lang, "", None, exe.is_some())),
    }
}

/// This computer's AnyBot was chosen before (the app opens straight to it).
pub fn chose_local(dir: &Path) -> bool {
    let here = local::here();
    host::load(dir).is_some_and(|url| here.as_ref().is_some_and(|h| same_machine(h, &url)))
}

/// Same host and port (http and https of this computer's AnyBot are one).
fn same_machine(a: &Url, b: &Url) -> bool {
    a.host_str() == b.host_str() && a.port_or_known_default() == b.port_or_known_default()
}

/// [`use_local`], with this computer's AnyBot at `here` and its program `exe`.
pub fn use_local_with(lang: Lang, dir: &Path, here: Option<&Url>, exe: Option<&Path>) -> Reply {
    match here.and_then(|u| local::ensure(u, exe)) {
        Some(at) => answer(lang, dir, at.as_str(), &at, Probe::Ready(at.clone())),
        None => Reply::Page(ask_with(
            lang,
            "",
            Some(text(lang, "setup.local_failed")),
            exe.is_some(),
        )),
    }
}

/// What to show for what `probe` found at `url` (typed as `typed`).
pub fn answer(lang: Lang, dir: &Path, typed: &str, url: &Url, found: Probe) -> Reply {
    let shown = url.as_str().trim_end_matches('/');
    let why = match found {
        Probe::Ready(at) => {
            return match host::save(dir, &at) {
                Ok(()) => Reply::Go(at),
                Err(e) => Reply::Page(ask(lang, typed, Some(&e.to_string()))),
            };
        }
        Probe::NotAnybot => fill(lang, "setup.not_anybot", &[("address", shown)]),
        Probe::Untrusted(at) => return untrusted_auto(lang, dir, &at, trust::Os::this()),
        Probe::Unreachable => fill(lang, "setup.unreachable", &[("address", shown)]),
    };
    Reply::Page(ask(lang, typed, Some(&why)))
}

/// The https at `at` is not trusted here: fetch its root, keep it, say how to trust it.
fn untrusted(lang: Lang, dir: &Path, at: &Url) -> String {
    let kept = trust::fetch_root(at).and_then(|der| {
        let path = trust::save_root(dir, &der).ok()?;
        Some((trust::fingerprint(&der), path))
    });
    let root = kept
        .as_ref()
        .map(|(fp, path)| (fp.as_str(), path.as_path()));
    trust::page(lang, trust::Os::this(), at, root, None)
}

/// The https at `at` is not trusted here. On a Mac nothing to look for: the root is fetched
/// and trusted at once (macOS asks for the password or Touch ID itself), then the host opens;
/// only when that does not work, the page with the button and the steps.
fn untrusted_auto(lang: Lang, dir: &Path, at: &Url, os: trust::Os) -> Reply {
    if os != trust::Os::Mac {
        return Reply::Page(untrusted(lang, dir, at));
    }
    let Some(file) = trust::fetch_root(at).and_then(|der| trust::save_root(dir, &der).ok()) else {
        return Reply::Page(untrusted(lang, dir, at));
    };
    match trust::install(os, &file) {
        Ok(()) => after_trust(lang, dir, at, &file),
        Err(why) => {
            let fp = std::fs::read(&file)
                .map(|der| trust::fingerprint(&der))
                .unwrap_or_default();
            Reply::Page(trust::page(lang, os, at, Some((&fp, &file)), Some(&why)))
        }
    }
}

/// The root was just trusted: the host opens; when its https is still not accepted the page says so,
/// instead of trusting (and asking for the password) again and again.
fn after_trust(lang: Lang, dir: &Path, at: &Url, file: &Path) -> Reply {
    match probe(at) {
        Probe::Untrusted(_) => {
            let fp = std::fs::read(file)
                .map(|der| trust::fingerprint(&der))
                .unwrap_or_default();
            Reply::Page(trust::page(
                lang,
                trust::Os::this(),
                at,
                Some((&fp, file)),
                Some(text(lang, "trust.still")),
            ))
        }
        found => answer(lang, dir, at.as_str(), at, found),
    }
}

/// 「信任並連線」: trust the kept root (the system asks for the password), then connect.
pub fn trust_and_connect(lang: Lang, dir: &Path, query: &str) -> Reply {
    let Some(at) = field(query, "address").and_then(|a| host::normalize(&a)) else {
        return Reply::Page(ask(lang, "", None));
    };
    let Some(file) = trust::saved_root(dir) else {
        return Reply::Page(untrusted(lang, dir, &at));
    };
    match trust::install(trust::Os::this(), &file) {
        Ok(()) => after_trust(lang, dir, &at, &file),
        Err(why) => {
            let fp = std::fs::read(&file)
                .map(|der| trust::fingerprint(&der))
                .unwrap_or_default();
            Reply::Page(trust::page(
                lang,
                trust::Os::this(),
                &at,
                Some((&fp, &file)),
                Some(&why),
            ))
        }
    }
}

/// 「打開根憑證」: hand the kept root to the system (the page stays as it is).
pub fn open_root(dir: &Path) -> std::io::Result<()> {
    match trust::saved_root(dir) {
        Some(path) => trust::open_root(&path),
        None => Err(std::io::ErrorKind::NotFound.into()),
    }
}

/// A page that sends the window on to `url`.
pub fn go(url: &Url) -> String {
    let to = esc(url.as_str());
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"refresh\" content=\"0;url={to}\"></head><body></body></html>"
    )
}

#[cfg(test)]
#[path = "setup_tests.rs"]
mod tests;
