//! AnyBot's desktop shell (M6-6): a native window on the host's website.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod access;
mod app;
mod catalog;
mod host;
mod links;
mod local;
mod notify;
mod probe;
mod setup;
#[cfg(test)]
mod test_support;
mod tray;
mod trust;

fn main() {
    #[cfg(windows)]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--hand")) {
        if let Some(dir) = std::env::args_os().nth(2) {
            if let Err(e) = local::resume_hand(std::path::Path::new(&dir)) {
                eprintln!("cannot resume hand: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    // asked by the shell itself in a new process: what macOS gives this app now
    if std::env::args().nth(1).as_deref() == Some(access::FLAG) {
        println!("{}", access::here().json());
        return;
    }
    // started at login: only the tray and the host, the window comes up when asked for
    let background = std::env::args().any(|a| a == app::BACKGROUND);
    if let Err(e) = app::run(background) {
        eprintln!("anybot-desktop: {e}");
        std::process::exit(1);
    }
}
