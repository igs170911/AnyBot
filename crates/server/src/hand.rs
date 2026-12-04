//! `anybot join`: this computer becomes a hand of another AnyBot (FR-mach-4, NFR-mach-7).

use std::future::Future;
use std::path::Path;

use std::sync::Arc;

use anybot_files::Files;
use anybot_machine::{Caps, Ended, Hand, HandGate, Saved, SessionCheck, Timing, pair};
use anybot_store::{Db, Vault};
use tokio::sync::watch;

use crate::tls::hostname;

/// What this computer can do, as far as can be seen without asking the user.
pub(crate) fn caps_here(engine_ready: bool) -> Caps {
    let browser = anybot_browser::find_browser().is_some();
    Caps::here(has_screen(), browser, engine_ready)
}

/// Whether a desktop is running here: a display socket exists (Linux), always on a Mac.
pub(crate) fn has_screen() -> bool {
    if cfg!(target_os = "macos") {
        return true;
    }
    if Path::new("/tmp/.X11-unix")
        .read_dir()
        .is_ok_and(|mut d| d.next().is_some())
    {
        return true;
    }
    std::fs::read_dir("/run/user").is_ok_and(|users| {
        users.flatten().any(|u| {
            std::fs::read_dir(u.path()).is_ok_and(|files| {
                files
                    .flatten()
                    .any(|f| f.file_name().to_string_lossy().starts_with("wayland-"))
            })
        })
    })
}

/// Pair with the host at `host` using `code` (when given), then stay connected
/// and run the host's tools until `stop` resolves or the host sends this
/// computer away. Messages go to the command line, so they are English.
pub async fn join(
    dir: &Path,
    host: Option<(&str, &str)>,
    stop: impl Future<Output = ()> + Send + 'static,
) -> Result<(), String> {
    let db = Db::open(dir).map_err(|e| format!("cannot open the database: {e}"))?;
    let vault = Vault::for_data_dir(dir);
    let engine = anybot_sandbox::Engine::detect("/proc/self/exe".into());
    let screen = crate::screen_here::backend_in(dir);
    let caps = crate::screen_here::caps_now(engine.available(), screen.as_ref()).await;
    let saved = match host {
        Some((addr, code)) => {
            let saved = pair(addr, code, &hostname(), caps.clone(), (&db, &vault, dir))
                .await
                .map_err(|e| e.to_string())?;
            println!(
                "paired with {} as machine {}; fingerprint {}",
                saved.host_name, saved.machine_id, saved.fingerprint
            );
            saved
        }
        None => Saved::load(dir)
            .ok_or("this folder has not paired yet; run: anybot join <host> <code>")?,
    };
    let key = vault
        .reveal_for_request(&db, saved.key_secret_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("the key of this machine is missing; pair again")?;
    let check = SessionCheck::default();
    let files = Files::new(vault.clone()).with_permit_check(Arc::new(check.clone()));
    // a command the hand started ends when the hand dies (NFR-files-5)
    let files = match std::env::current_exe() {
        Ok(me) if !cfg!(test) => files.with_watchdog(me),
        _ => files,
    };
    // the screen tool of this computer asks the host's gate for what it is about to do
    let asks = Arc::new(HandGate::default());
    let screen_tool = anybot_screen::Screen::new(screen.clone(), asks.clone());
    let permit: Arc<dyn anybot_tools::PermitCheck> = Arc::new(check.clone());
    let mut tools = files.tools();
    tools.extend(screen_tool.tools(&permit));
    let hand = Hand::new(
        (saved, key, caps),
        (db, dir.to_path_buf()),
        tools,
        check,
        Timing::default(),
    )
    .with_gate(asks)
    .with_rechecker(Arc::new(crate::screen_here::HandRecheck {
        engine_ready: engine.available(),
        screen,
    }));
    let (stop_tx, stop_rx) = watch::channel(false);
    tokio::spawn(async move {
        stop.await;
        let _ = stop_tx.send(true);
    });
    match hand.run(stop_rx).await {
        Ended::Stopped => Ok(()),
        Ended::Fatal(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-mach-6
    #[test]
    fn this_computer_reports_what_it_can_do() {
        let c = caps_here(true);
        assert!(c.sandbox);
        assert!(!c.os.is_empty());
        assert_eq!(c.protocol, anybot_machine::PROTOCOL);
    }

    #[tokio::test]
    async fn a_folder_that_never_paired_cannot_just_run() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/server-tests/hand-unpaired");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("master.key"), "ab".repeat(32)).unwrap();
        let err = join(&dir, None, std::future::ready(())).await.unwrap_err();
        assert!(err.contains("has not paired"), "{err}");
    }
}
