//! Puts the shell together: the window, its one local page, and the host it opens.

use std::path::PathBuf;

use tauri::{AppHandle, Manager, Runtime, Url, WebviewUrl, WebviewWindowBuilder, http};

use crate::catalog::Lang;
use crate::setup::{self, Reply};

/// The label of the one window.
pub const MAIN: &str = "main";

/// The shell's own page: `start` tries the remembered host, `/` asks for a new one.
pub fn local_url(path: &str) -> Option<Url> {
    Url::parse("anybot://localhost/").ok()?.join(path).ok()
}

/// Where the shell remembers its host.
fn config_dir<R: Runtime>(app: &AppHandle<R>) -> PathBuf {
    app.path().app_config_dir().unwrap_or_default()
}

/// Answer a request for the shell's own page.
fn local<R: Runtime>(app: &AppHandle<R>, lang: Lang, uri: &http::Uri) -> http::Response<Vec<u8>> {
    let dir = config_dir(app);
    let reply = match uri.path() {
        "/connect" => setup::connect(lang, &dir, uri.query().unwrap_or_default()),
        "/start" => setup::start(lang, &dir),
        "/open-root" => {
            // the page stays as it is: the system opens the certificate beside it
            if let Err(e) = setup::open_root(&dir) {
                eprintln!("anybot-desktop: cannot open the root certificate: {e}");
            }
            return http::Response::builder()
                .status(http::StatusCode::NO_CONTENT)
                .body(Vec::new())
                .unwrap_or_default();
        }
        _ => Reply::Page(setup::ask(lang, "", None)),
    };
    let html = match reply {
        Reply::Page(p) => p,
        Reply::Go(url) => setup::go(&url),
    };
    http::Response::builder()
        .header(http::header::CONTENT_TYPE, "text/html; charset=utf-8")
        .body(html.clone().into_bytes())
        .unwrap_or_else(|_| http::Response::new(html.into_bytes()))
}

fn open_window<R: Runtime>(app: &AppHandle<R>) -> Result<(), Box<dyn std::error::Error>> {
    WebviewWindowBuilder::new(
        app,
        MAIN,
        WebviewUrl::CustomProtocol(local_url("start").ok_or("no start page")?),
    )
    .title("AnyBot")
    .inner_size(1280.0, 840.0)
    .min_inner_size(420.0, 560.0)
    .build()?;
    Ok(())
}

/// Build and run the shell until it is quit.
pub fn run() -> tauri::Result<()> {
    let lang = Lang::of_system();
    let app = tauri::Builder::default()
        .register_asynchronous_uri_scheme_protocol("anybot", move |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            let uri = req.uri().clone();
            // trying a host waits on the network: never on the window's thread
            std::thread::spawn(move || responder.respond(local(&app, lang, &uri)));
        })
        .setup(|app| open_window(app.handle()))
        .build(tauri::generate_context!())?;
    app.run(|_, _| {});
    Ok(())
}
