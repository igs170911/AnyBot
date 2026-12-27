//! What an installed AnyBot brings by itself at its first start, whichever way it was installed (a package, a
//! double-click, one line): everything of the list that takes no password. Node.js, a Chromium when there is no
//! browser, the skills' Python packages; the screen tool's driver comes with `screen_here::warm_up`. What takes
//! this computer's password stays on 管理 › 系統 › 這台電腦 with its 「安裝」.

use std::path::Path;

use anybot_tools::needs::Probe;

use crate::api::needs::{BUSY, brings_itself, report};
use crate::hand::has_screen;
use crate::needs_here::{Target, data_dir, install};
use crate::state::AppState;

/// Whether `exe` is an installed AnyBot: every installer calls it `anybot-host`. A build started from its folder
/// (tests, `make run`) brings nothing by itself.
fn installed(exe: &Path) -> bool {
    exe.file_stem().is_some_and(|n| n == "anybot-host")
}

/// Bring what is missing, in the background, one thing after the other; what fails is tried at the next start.
pub(crate) async fn bring(state: AppState) {
    if !std::env::current_exe().is_ok_and(|e| installed(&e)) {
        return;
    }
    tokio::select! {
        () = bring_all(&state) => {}
        () = state.shutting_down() => {}
    }
}

async fn bring_all(state: &AppState) {
    let _one = BUSY.lock().await;
    let probe = Probe::here(has_screen());
    let before = report(state).await;
    let lacking = before.lacking();
    if lacking.contains(&"node") && brings_itself("node", &before.manager) {
        match crate::node_here::install(&probe.home).await {
            Ok(at) => eprintln!("put in Node.js: {}", at.display()),
            Err(why) => eprintln!("could not put in Node.js: {why}"),
        }
    }
    if lacking.contains(&"browser") && state.browser().chromium_mb().is_some() {
        match state.browser().install_chromium().await {
            Ok(at) => eprintln!("put in Chromium: {}", at.display()),
            Err(why) => eprintln!("could not put in Chromium: {why}"),
        }
    }
    if lacking.contains(&"python_libs") {
        let data = data_dir(state.db());
        let target = Target {
            probe: &probe,
            data: &data,
            ask_password: false,
            packages: false,
        };
        if let Some(why) = install(&target).await.failed {
            eprintln!("could not put in the skills' Python packages: {why}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::installed;
    use std::path::Path;

    #[test]
    fn only_an_installed_program_brings_things_by_itself() {
        for yes in ["/usr/lib/anybot/anybot-host", "/x/anybot-host.exe"] {
            assert!(installed(Path::new(yes)), "{yes}");
        }
        for no in ["/repo/target/debug/anybot", "/x/anybot.exe"] {
            assert!(!installed(Path::new(no)), "{no}");
        }
    }
}
