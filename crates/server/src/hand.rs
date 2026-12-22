//! `anybot join`: this computer becomes a hand of another AnyBot (FR-mach-4, NFR-mach-7).

use std::future::Future;
use std::path::Path;

use std::sync::Arc;

use anybot_files::Files;
use anybot_machine::{
    Asker, Caps, Ended, Hand, HandRules, RemoteFills, RemoteGate, RemotePostCheck, Saved,
    SessionCheck, Timing, pair,
};
use anybot_store::{Db, Vault};
use anybot_tools::{PermitCheck, Tool};
use tokio::sync::watch;

use crate::tls::hostname;

/// What this computer can do, as far as can be seen without asking the user.
pub(crate) fn caps_here(engine_ready: bool) -> Caps {
    let screen = has_screen();
    let needs = anybot_tools::needs::check(&anybot_tools::needs::Probe::here(screen));
    let browser = needs.lacking().iter().all(|id| *id != "browser");
    Caps::here(screen, browser, engine_ready).with_needs(needs)
}

/// Whether a desktop is running here: a display socket exists (Linux), always on a Mac. A server with no desktop has none, so it reports no screen (FR-mach-23).
pub(crate) fn has_screen() -> bool {
    cfg!(target_os = "macos") || has_display_in(Path::new("/tmp/.X11-unix"), Path::new("/run/user"))
}

/// Whether `x11` holds an X socket or a folder of `run_user` holds a Wayland one.
fn has_display_in(x11: &Path, run_user: &Path) -> bool {
    if x11.read_dir().is_ok_and(|mut d| d.next().is_some()) {
        return true;
    }
    std::fs::read_dir(run_user).is_ok_and(|users| {
        users.flatten().any(|u| {
            std::fs::read_dir(u.path()).is_ok_and(|files| {
                files
                    .flatten()
                    .any(|f| f.file_name().to_string_lossy().starts_with("wayland-"))
            })
        })
    })
}

/// The browser of a hand: its gate and its secrets are the host's, so every
/// page it opens and every password it types was approved there (FR-mach-23,
/// FR-sec-18); the check that reads words before they are sent is the host's too.
fn browser_tools(
    db: &Db,
    asker: &Asker,
    check: &Arc<dyn PermitCheck>,
) -> (anybot_browser::Browser, Vec<Arc<dyn Tool>>) {
    let mut browser =
        anybot_browser::Browser::new(db.clone(), Arc::new(RemoteGate::new(asker.clone())))
            .with_fills(Arc::new(RemoteFills::new(asker.clone())))
            .with_post_check(Arc::new(RemotePostCheck::new(asker.clone())));
    // a browser ends with the hand, even when the hand is killed
    if let (false, Ok(me)) = (cfg!(test), std::env::current_exe()) {
        browser = browser.with_watchdog(me);
    }
    let tools = browser
        .tools(check)
        .into_iter()
        .filter(|t| t.name() == "browser")
        .collect();
    (browser, tools)
}

/// The tools a hand runs for the host, and its browser when it has one (for the live view of its tabs).
fn hand_tools(
    files: &Files,
    db: &Db,
    asker: &Asker,
    (check, screen): (&SessionCheck, &Arc<dyn anybot_screen::Backend>),
    has_browser: bool,
) -> (Vec<Arc<dyn Tool>>, Option<anybot_browser::Browser>) {
    let permit: Arc<dyn PermitCheck> = Arc::new(check.clone());
    let mut tools = files.tools();
    let mut tabs = None;
    if has_browser {
        let (browser, more) = browser_tools(db, asker, &permit);
        tools.extend(more);
        tabs = Some(browser);
    }
    // the screen tool of this computer asks the host's gate for each action (program, window, button),
    // and a password it types comes from the host, once per yes (FR-sec-18)
    let screen_tool = anybot_screen::Screen::new(
        screen.clone(),
        Arc::new(anybot_machine::RemoteGate::new(asker.clone())),
    )
    .with_fills(Arc::new(RemoteFills::new(asker.clone())));
    // the host sends a call with `desk` when another conversation has this screen: it runs on the Bot's own desktop
    let screen_tool = crate::screen_here::with_desks(screen_tool, &db_dir(db));
    tools.extend(screen_tool.desk_tools(&permit));
    (tools, tabs)
}

/// The data folder of the database `db`.
fn db_dir(db: &Db) -> std::path::PathBuf {
    db.path()
        .parent()
        .map_or_else(|| ".".into(), Path::to_path_buf)
}

/// Write what keeps this hand running after a reboot (systemd on Linux, an app and a
/// launchd agent on a Mac); what to tell the user to run (FR-mach-23).
fn keep_running(dir: &Path, host_name: &str) -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    match crate::hand_service::write(dir, &exe, host_name) {
        Ok(how) => how,
        Err(e) => {
            eprintln!("could not set up the background service: {e}");
            None
        }
    }
}

/// Pair for a native service. The service takes over only after the folder lock is released.
pub async fn pair_service(dir: &Path, addr: &str, code: &str) -> Result<(), String> {
    let db = Db::open(dir).map_err(|e| e.to_string())?;
    let vault = Vault::for_data_dir(dir);
    let engine = anybot_sandbox::Engine::detect("/proc/self/exe".into());
    let screen = crate::screen_here::backend_in(dir);
    let caps = crate::screen_here::caps_now(engine.available(), screen.as_ref()).await;
    pair(addr, code, &hostname(), caps, (&db, &vault, dir))
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Pair with the host at `host` using `code` (when given), then stay connected
/// and run the host's tools until `stop` resolves or the host sends this
/// computer away. Messages go to the command line, so they are English.
pub async fn join(
    dir: &Path,
    host: Option<(&str, &str)>,
    stop: impl Future<Output = ()> + Send + 'static,
) -> Result<bool, String> {
    let db = Db::open(dir).map_err(|e| format!("cannot open the database: {e}"))?;
    let left = crate::end_leftover_commands(&db).await;
    if left > 0 {
        eprintln!("ended {left} command(s) left running by the last run");
    }
    let vault = Vault::for_data_dir(dir);
    let engine = anybot_sandbox::Engine::detect("/proc/self/exe".into());
    let screen = crate::screen_here::backend_in(dir);
    // Pairing must not wait for the screen driver download. HandRecheck can provision it later.
    let caps = crate::screen_here::caps_now(engine.available(), screen.as_ref()).await;
    let saved = paired_or_saved(dir, host, caps.clone(), (&db, &vault)).await?;
    let key = vault
        .reveal_for_request(&db, saved.key_secret_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("the key of this machine is missing; pair again")?;
    let saved_host = saved.host_name.clone();
    let check = SessionCheck::default();
    // commands here start in this computer's own sandbox, closed to what the host says (FR-files-6)
    let home = std::env::home_dir().unwrap_or_default();
    let rules = Arc::new(HandRules::new(dir, home.clone()));
    let jail = Arc::new(anybot_sandbox::Jail::new(engine, rules.clone(), home));
    let files = Files::new(vault.clone())
        .with_sandbox(jail.clone())
        .with_hide(jail)
        .with_permit_check(Arc::new(check.clone()));
    // a command the hand started ends when the hand dies (NFR-files-5)
    let files = match std::env::current_exe() {
        Ok(me) if !cfg!(test) => files.with_watchdog(me),
        _ => files,
    };
    let asker = Asker::default();
    let (tools, tabs) = hand_tools(&files, &db, &asker, (&check, &screen), caps.browser);
    let engine_ready = caps.sandbox;
    let hand = Hand::new(
        (saved, key, caps),
        (db, dir.to_path_buf()),
        tools,
        (check, asker, rules),
        Timing::default(),
    )
    .with_live(Arc::new(crate::screen_here::HandScreen {
        screen: screen.clone(),
        encoders: Arc::new(crate::video::Encoders::new(dir)),
        person: anybot_screen::Person::default(),
    }))
    .with_rechecker(Arc::new(crate::screen_here::HandRecheck {
        engine_ready,
        screen,
    }));
    let hand = with_update(hand, dir, saved_host);
    let browser = tabs.clone();
    let hand = match tabs {
        Some(browser) => hand.with_live_browser(Arc::new(crate::hand_tab::HandTabs(browser))),
        None => hand,
    };
    let (stop_tx, stop_rx) = watch::channel(false);
    tokio::spawn(async move {
        stop.await;
        let _ = stop_tx.send(true);
    });
    let ended = hand.run(stop_rx).await;
    if let Some(browser) = browser {
        browser.shutdown_all().await;
    }
    match ended {
        Ended::Stopped => Ok(false),
        Ended::Fatal(e) => Err(e.to_string()),
        Ended::Updated(v) => {
            println!("updated to {v}; starting again");
            Ok(true)
        }
    }
}

/// Pair with `host` when given (writing what keeps the hand running), or the pairing this folder kept.
async fn paired_or_saved(
    dir: &Path,
    host: Option<(&str, &str)>,
    caps: anybot_machine::Caps,
    (db, vault): (&Db, &Vault),
) -> Result<Saved, String> {
    match host {
        Some((addr, code)) => {
            let saved = pair(addr, code, &hostname(), caps, (db, vault, dir))
                .await
                .map_err(|e| e.to_string())?;
            let how = keep_running(dir, &saved.host_name);
            println!(
                "paired with {} as machine {}; fingerprint {}",
                saved.host_name, saved.machine_id, saved.fingerprint
            );
            if let Some(how) = how {
                println!("{how}");
            }
            Ok(saved)
        }
        None => Saved::load(dir).ok_or_else(|| {
            "this folder has not paired yet; run: anybot join <host> <code>".to_owned()
        }),
    }
}

/// The host's version comes over the same connection and is checked here (FR-set-27).
fn with_update(hand: Hand, dir: &Path, host_name: String) -> Hand {
    match std::env::current_exe() {
        Ok(exe) if crate::update::native::kind(&exe).is_none() => {
            hand.with_self_update(Arc::new(crate::update::HandUpdate {
                dir: dir.to_path_buf(),
                exe,
                host_name,
            }))
        }
        _ => hand,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-mach-23
    #[test]
    fn a_computer_with_no_display_socket_reports_no_screen() {
        let base = anybot_store::scratch::path("server-tests", "display");
        let (x11, run) = (base.join("x11"), base.join("run"));
        std::fs::create_dir_all(run.join("1000")).unwrap();
        std::fs::create_dir_all(&x11).unwrap();
        assert!(!has_display_in(&x11, &run));
        std::fs::write(run.join("1000/wayland-0"), "").unwrap();
        assert!(has_display_in(&x11, &run));
        std::fs::remove_file(run.join("1000/wayland-0")).unwrap();
        std::fs::write(x11.join("X0"), "").unwrap();
        assert!(has_display_in(&x11, &run));
    }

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
        let dir = anybot_store::scratch::path("server-tests", "hand-unpaired");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("master.key"), "ab".repeat(32)).unwrap();
        let err = join(&dir, None, std::future::ready(())).await.unwrap_err();
        assert!(err.contains("has not paired"), "{err}");
    }
}
