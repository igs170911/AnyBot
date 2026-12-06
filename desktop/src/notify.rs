//! Native notifications for the host's page (no https or push service needed): the one command
//! the host may call, and the bridge the page sees as `window.anybotShell`.

use serde::Deserialize;
use tauri::ipc::CapabilityBuilder;
use tauri::{AppHandle, Manager, Runtime, Url};

use crate::app::{MAIN, config_dir};
use crate::catalog::Lang;
use crate::tray::show;

/// What the page puts on `window`: `anybotShell.notify(note)` calls the `notify` command.
pub const BRIDGE: &str = r"
window.anybotShell = Object.freeze({
  notify: (note) => window.__TAURI_INTERNALS__.invoke('notify', { note }),
});
// the page's interface language (<html lang>) is told to the shell: its own texts follow it
if (location.protocol !== 'anybot:') {
  let told = '';
  const tell = () => {
    const lang = document.documentElement.lang === 'en' ? 'en' : 'zh-TW';
    if (lang === told) return;
    told = lang;
    window.__TAURI_INTERNALS__.invoke('set_lang', { lang }).catch(() => {});
  };
  new MutationObserver(tell).observe(document.documentElement, {
    attributes: true,
    attributeFilter: ['lang'],
  });
  document.addEventListener('DOMContentLoaded', tell);
}
";

/// A notification from the page (`web/src/lib/shell.ts`).
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Note {
    pub title: String,
    pub body: String,
    /// The `#/…` route a click opens; empty opens nothing.
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub tag: String,
}

/// The script that opens `url` in the page, if it is one of the page's own routes.
pub fn route_script(url: &str) -> Option<String> {
    let ok = url.starts_with("#/") && !url.chars().any(char::is_control);
    let quoted = serde_json::to_string(url).ok()?;
    ok.then(|| format!("location.hash = {quoted};"))
}

/// Only the host's own origin may call `notify` (and nothing else): added when it is opened.
pub fn allow_host<R: Runtime>(app: &AppHandle<R>, origin: &Url) {
    let cap = CapabilityBuilder::new(format!("host-{}", origin.as_str()))
        .remote(format!("{}*", origin.as_str()))
        .window(MAIN)
        .permission("allow-notify")
        .permission("allow-set-lang");
    if let Err(e) = app.add_capability(cap) {
        eprintln!("anybot-desktop: cannot let {origin} send notifications: {e}");
    }
}

/// Show `note`; a click brings the window up on its route.
#[tauri::command]
pub fn notify<R: Runtime>(app: AppHandle<R>, note: Note) {
    // waiting for the click blocks: never on the window's thread
    std::thread::spawn(move || {
        let mut n = notify_rust::Notification::new();
        n.appname("AnyBot").summary(&note.title).body(&note.body);
        // a click is the "default" action (a Mac reports it as that too)
        #[cfg(not(target_os = "macos"))]
        n.action("default", "AnyBot");
        match n.show() {
            Ok(handle) => handle.wait_for_action(|act| {
                if act == "default" {
                    opened(&app, &note.url);
                }
            }),
            Err(e) => eprintln!("anybot-desktop: notification failed: {e}"),
        }
    });
}

/// The host's page tells its interface language: remembered, and the tray menu follows it.
#[tauri::command]
pub fn set_lang<R: Runtime>(app: AppHandle<R>, lang: &str) {
    let lang = Lang::from_tag(lang);
    // writing a file: never on the window's thread
    std::thread::spawn(move || {
        let dir = config_dir(&app);
        if Lang::saved(&dir) == lang {
            return;
        }
        if let Err(e) = crate::host::save_lang(&dir, lang.tag()) {
            eprintln!("anybot-desktop: cannot remember the language: {e}");
        }
        crate::tray::relabel(&app, lang);
    });
}

/// The notification was clicked: the window comes up on its conversation.
fn opened<R: Runtime>(app: &AppHandle<R>, url: &str) {
    show(app);
    if let (Some(w), Some(js)) = (app.get_webview_window(MAIN), route_script(url)) {
        let _ = w.eval(js);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_reads_what_the_page_sends() {
        let n: Note = serde_json::from_str(
            r##"{"title":"小研","body":"做好了","url":"#/chat/1/2","tag":"bot-1"}"##,
        )
        .unwrap();
        assert_eq!(n.url, "#/chat/1/2");
        let bare: Note = serde_json::from_str(r#"{"title":"AnyBot","body":"x"}"#).unwrap();
        assert_eq!((bare.url.as_str(), bare.tag.as_str()), ("", ""));
    }

    #[test]
    fn only_the_pages_own_routes_are_opened() {
        assert_eq!(
            route_script("#/chat/3/8").as_deref(),
            Some(r##"location.hash = "#/chat/3/8";"##)
        );
        assert_eq!(
            route_script("#/x\";alert(1);//").as_deref(),
            Some(r##"location.hash = "#/x\";alert(1);//";"##)
        );
        for bad in ["", "https://evil.example", "javascript:alert(1)", "#/a\nb"] {
            assert_eq!(route_script(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_bridge_calls_the_notify_command() {
        assert!(BRIDGE.contains("window.anybotShell"));
        assert!(BRIDGE.contains("invoke('notify', { note })"));
        assert!(BRIDGE.contains("invoke('set_lang', { lang })"));
    }
}
