//! Puts the shell together: the window, its one local page, and the host it opens.

use std::path::PathBuf;

use tauri::{
    AppHandle, Manager, RunEvent, Runtime, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent, http,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::access::Switch;
use crate::catalog::Lang;
use crate::host;
use crate::links;
use crate::notify;
use crate::setup::{self, Reply};
use crate::tray;

/// The label of the one window.
pub const MAIN: &str = "main";

/// The shell's own page: `start` tries the remembered host, `/` asks for a new one.
pub fn local_url(path: &str) -> Option<Url> {
    Url::parse("anybot://localhost/").ok()?.join(path).ok()
}

/// Where the shell remembers its host.
pub fn config_dir<R: Runtime>(app: &AppHandle<R>) -> PathBuf {
    app.path().app_config_dir().unwrap_or_default()
}

/// Answer a request for the shell's own page.
fn local<R: Runtime>(app: &AppHandle<R>, uri: &http::Uri) -> http::Response<Vec<u8>> {
    let dir = config_dir(app);
    let lang = Lang::saved(&dir);
    let query = uri.query().unwrap_or_default();
    let reply = match uri.path() {
        "/access/open" => {
            crate::access::open(setup::field(query, "which").and_then(|k| Switch::from_key(&k)));
            return empty();
        }
        "/access/state" => {
            return http::Response::builder()
                .header(http::header::CONTENT_TYPE, "application/json")
                .body(crate::access::fresh().json().into_bytes())
                .unwrap_or_default();
        }
        // this computer's AnyBot works this computer's screen: on a Mac its switches come first
        "/start" if setup::chose_local(&dir) => local_or_access(lang, &dir, query),
        "/start" => setup::start(lang, &dir),
        "/local" | "/access" => local_or_access(lang, &dir, query),
        "/connect" => setup::connect(lang, &dir, uri.query().unwrap_or_default()),
        "/trust" => setup::trust_and_connect(lang, &dir, uri.query().unwrap_or_default()),
        "/open-root" => {
            // the page stays as it is: the system opens the certificate beside it
            if let Err(e) = setup::open_root(&dir) {
                eprintln!("anybot-desktop: cannot open the root certificate: {e}");
            }
            return empty();
        }
        _ => Reply::Page(setup::ask(lang, "", None)),
    };
    let html = match reply {
        Reply::Page(p) => p,
        Reply::Go(url) => {
            notify::allow_host(app, &url);
            setup::go(&url)
        }
    };
    http::Response::builder()
        .header(http::header::CONTENT_TYPE, "text/html; charset=utf-8")
        .body(html.clone().into_bytes())
        .unwrap_or_else(|_| http::Response::new(html.into_bytes()))
}

/// 「用這台電腦」: a Mac with a screen switch off (not skipped) shows the switches first, then this computer's AnyBot.
fn local_or_access(lang: Lang, dir: &std::path::Path, query: &str) -> Reply {
    if setup::field(query, "skip").is_some() {
        crate::access::skip();
    }
    match crate::access::needed() {
        Some(given) => Reply::Page(crate::access::page(lang, given)),
        None => setup::use_local(lang, dir),
    }
}

/// Nothing to show: the page stays as it is.
fn empty() -> http::Response<Vec<u8>> {
    http::Response::builder()
        .status(http::StatusCode::NO_CONTENT)
        .body(Vec::new())
        .unwrap_or_default()
}

/// The argument the login start gives: the shell starts with its window hidden (the start page still
/// runs, so this computer's AnyBot is started), the tray brings it up.
pub const BACKGROUND: &str = "--background";

fn open_window<R: Runtime>(
    app: &AppHandle<R>,
    visible: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = config_dir(app);
    WebviewWindowBuilder::new(
        app,
        MAIN,
        WebviewUrl::CustomProtocol(local_url("start").ok_or("no start page")?),
    )
    .title("AnyBot")
    .initialization_script(notify::BRIDGE)
    .on_new_window(move |url, _| links::answer(&url, host::load(&dir).as_ref()))
    .inner_size(1280.0, 840.0)
    .min_inner_size(420.0, 560.0)
    .visible(visible)
    .build()?;
    Ok(())
}

/// The shortcut brings the window up; where the system does not allow it
/// (Wayland), starting `anybot-desktop` again from a key binding does the same.
fn shortcut<R: Runtime>(app: &AppHandle<R>) {
    if let Err(e) = app.global_shortcut().register(tray::SHORTCUT) {
        eprintln!(
            "anybot-desktop: shortcut {} not available: {e}",
            tray::SHORTCUT
        );
    }
}

/// Build and run the shell until it is quit.
pub fn run(background: bool) -> tauri::Result<()> {
    let app = tauri::Builder::default()
        // a second start only brings the running one up (first, before any other plugin)
        .plugin(tauri_plugin_single_instance::init(|app, _, _| tray::show(app)))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, e| {
                    if e.state == ShortcutState::Pressed {
                        tray::show(app);
                    }
                })
                .build(),
        )
        .register_asynchronous_uri_scheme_protocol("anybot", |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            let uri = req.uri().clone();
            // trying a host waits on the network: never on the window's thread
            std::thread::spawn(move || responder.respond(local(&app, &uri)));
        })
        .invoke_handler(tauri::generate_handler![notify::notify, notify::set_lang])
        .on_window_event(|w, e| {
            // closing only hides: the shell keeps running for notifications
            if let WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .setup(move |app| {
            // a Mac shows notifications under the app's own name and icon
            #[cfg(target_os = "macos")]
            let _ = notify_rust::set_application("com.anybot.desktop");
            open_window(app.handle(), !background)?;
            tray::install(app.handle(), Lang::saved(&config_dir(app.handle())))?;
            shortcut(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())?;
    app.run(|app, e| on_run(app, &e));
    Ok(())
}

fn on_run<R: Runtime>(app: &AppHandle<R>, e: &RunEvent) {
    // the Dock icon was clicked while the window was hidden
    #[cfg(target_os = "macos")]
    if let RunEvent::Reopen { .. } = e {
        tray::show(app);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, e);
}
