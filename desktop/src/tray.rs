//! Staying around: the tray menu (open, change host, quit), bringing the window back, the shortcut.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime};

use crate::app::{MAIN, local_url};
use crate::catalog::{Lang, text};

/// The shortcut that brings the window up from anywhere (⌘⇧Space on a Mac).
pub const SHORTCUT: &str = "CommandOrControl+Shift+Space";

/// What a tray menu entry does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Open,
    ChangeHost,
    Quit,
}

const ENTRIES: [(&str, &str, Action); 3] = [
    ("open", "tray.open", Action::Open),
    ("host", "tray.host", Action::ChangeHost),
    ("quit", "tray.quit", Action::Quit),
];

/// The action of a menu entry's id.
pub fn action(id: &str) -> Option<Action> {
    ENTRIES
        .iter()
        .find(|(i, _, _)| *i == id)
        .map(|(_, _, a)| *a)
}

/// Bring the window to the front (from the tray, the Dock, the shortcut or a second start).
pub fn show<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Show the shell's own page to type another host.
fn change_host<R: Runtime>(app: &AppHandle<R>) {
    if let (Some(w), Some(url)) = (app.get_webview_window(MAIN), local_url("ask")) {
        let _ = w.navigate(url);
    }
    show(app);
}

fn run<R: Runtime>(app: &AppHandle<R>, act: Action) {
    match act {
        Action::Open => show(app),
        Action::ChangeHost => change_host(app),
        Action::Quit => app.exit(0),
    }
}

fn menu<R: Runtime>(app: &AppHandle<R>, lang: Lang) -> tauri::Result<Menu<R>> {
    let items = ENTRIES
        .iter()
        .map(|(id, key, _)| MenuItem::with_id(app, *id, text(lang, key), true, None::<&str>))
        .collect::<tauri::Result<Vec<_>>>()?;
    let refs: Vec<&dyn tauri::menu::IsMenuItem<R>> = items
        .iter()
        .map(|i| i as &dyn tauri::menu::IsMenuItem<R>)
        .collect();
    Menu::with_items(app, &refs)
}

/// The host's language became known or changed: the menu is written again.
pub fn relabel<R: Runtime>(app: &AppHandle<R>, lang: Lang) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("main"), menu(app, lang)) {
        let _ = tray.set_menu(Some(menu));
    }
}

/// Put the tray icon up with its menu in `lang`.
pub fn install<R: Runtime>(app: &AppHandle<R>, lang: Lang) -> tauri::Result<()> {
    let menu = menu(app, lang)?;
    let mut tray = TrayIconBuilder::with_id("main")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("AnyBot")
        .on_menu_event(|app, e| {
            if let Some(act) = action(e.id().as_ref()) {
                run(app, act);
            }
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_menu_entry_has_an_action_and_words_in_both_languages() {
        assert_eq!(action("open"), Some(Action::Open));
        assert_eq!(action("host"), Some(Action::ChangeHost));
        assert_eq!(action("quit"), Some(Action::Quit));
        assert_eq!(action("other"), None);
        for (_, key, _) in ENTRIES {
            for lang in [Lang::ZhTw, Lang::En] {
                assert_ne!(text(lang, key), key, "{key} has no words");
            }
        }
    }

    #[test]
    fn the_shortcut_parses() {
        let parsed: Result<tauri_plugin_global_shortcut::Shortcut, _> = SHORTCUT.parse();
        assert!(parsed.is_ok(), "{parsed:?}");
    }
}
