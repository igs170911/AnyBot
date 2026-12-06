//! AnyBot's desktop shell (M6-6): a native window on the host's website.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod catalog;
mod host;
mod local;
mod notify;
mod probe;
mod setup;
#[cfg(test)]
mod test_support;
mod tray;
mod trust;

fn main() {
    if let Err(e) = app::run() {
        eprintln!("anybot-desktop: {e}");
        std::process::exit(1);
    }
}
