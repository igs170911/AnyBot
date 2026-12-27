//! The `anybot` executable.

mod cli;
mod data_dir;
mod reset;
mod restart;
#[cfg(unix)]
mod run_here;

use std::path::PathBuf;
use std::process::ExitCode;

use cli::Command;

fn main() -> ExitCode {
    // `anybot __anybot_sandbox <rules> -- program args`: this binary as the
    // launcher that closes a command in (the sandbox, #115); not for people.
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    let rest: Vec<std::ffi::OsString> = args.collect();
    if first
        .as_ref()
        .is_some_and(|a| a == anybot_server::SANDBOX_ARG)
    {
        anybot_server::sandbox_launch(&rest);
    }
    // `anybot __anybot_watch <pgid> <pid>`: ends a command's group when AnyBot dies (NFR-files-5)
    if first
        .as_ref()
        .is_some_and(|a| a == anybot_server::WATCH_ARG)
    {
        anybot_server::command_watch(&rest);
    }
    #[cfg(unix)]
    if first.as_ref().is_some_and(|a| a == run_here::ARG) {
        eprintln!("{}", run_here::start(&rest));
        return ExitCode::FAILURE;
    }
    // `anybot __anybot_version`: how a downloaded update is tried before it takes over (FR-set-26)
    if first.is_some_and(|a| a == anybot_server::UPDATE_VERSION_ARG) {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let hidden = std::env::args_os().nth(1);
    let result = if hidden.as_ref().is_some_and(|a| a == "__anybot_pair") {
        pair_service(&rest)
    } else if hidden.as_ref().is_some_and(|a| a == "__anybot_node") {
        // the installer: AnyBot's own Node.js for this person
        anybot_server::install_node().map(|at| println!("{}", at.display()))
    } else if hidden.is_some_and(|a| a == "__anybot_screen_driver") {
        // the installer, before the first start: `anybot __anybot_screen_driver <data folder>`
        screen_driver(&rest)
    } else {
        run(std::env::args_os().skip(1))
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::FAILURE
        }
    }
}

fn screen_driver(args: &[std::ffi::OsString]) -> Result<(), String> {
    let [dir] = args else {
        return Err("usage: anybot __anybot_screen_driver <data folder>".into());
    };
    let dir = std::path::absolute(dir).map_err(|e| e.to_string())?;
    println!("{}", anybot_server::fetch_screen_driver(&dir)?.display());
    Ok(())
}

fn pair_service(args: &[std::ffi::OsString]) -> Result<(), String> {
    let [addr, code, dir] = args else {
        return Err("usage: anybot join <host> <code>".into());
    };
    let dir = std::path::absolute(dir).map_err(|e| e.to_string())?;
    let opened = data_dir::open(&dir)?;
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?
        .block_on(anybot_server::pair_service(
            opened.path(),
            &addr.to_string_lossy(),
            &code.to_string_lossy(),
        ))
}

fn run<I>(args: I) -> Result<(), String>
where
    I: IntoIterator<Item = std::ffi::OsString>,
{
    let command = cli::parse_args(args).map_err(|e| format!("{e}\n{}", cli::USAGE))?;
    match command {
        Command::Join { host, data } => join(host.as_ref(), data),
        Command::ResetPassword { data } => {
            let dir = match data {
                Some(d) => d,
                None => data_dir::default_data_dir()?,
            };
            reset::reset_password(&dir)
        }
        Command::Run { data } => {
            let dir: PathBuf = match data {
                Some(d) => d,
                None => data_dir::default_data_dir()?,
            };
            let dir =
                std::path::absolute(&dir).map_err(|e| format!("cannot use the folder: {e}"))?;
            // taken now: once an update replaces the file, the system names the deleted one
            let me =
                std::env::current_exe().map_err(|e| format!("cannot find this program: {e}"))?;
            match serve_dir(&dir, &me) {
                Ok(true) => restart::start_again(&me),
                Ok(false) => Ok(()),
                // a new version that cannot start puts the one before back and starts it
                Err(msg) if anybot_server::back_out_update(&dir, &me, &msg) => {
                    eprintln!("{msg}\nthe update did not start; going back to the version before");
                    restart::start_again(&me)
                }
                Err(msg) => Err(msg),
            }
        }
    }
}

/// Open the folder and serve it; true when a restart was asked for (the
/// database and the folder's lock are let go of before the caller starts again).
fn serve_dir(dir: &std::path::Path, me: &std::path::Path) -> Result<bool, String> {
    let opened = data_dir::open(dir)?;
    let db = anybot_store::Db::open(opened.path())
        .map_err(|e| format!("cannot open the database: {e}"))?;
    serve_forever(&db, opened.path(), me)
}

/// `anybot join`: pair (when given a host and a code) and work for that host until stopped.
fn join(host: Option<&(String, String)>, data: Option<PathBuf>) -> Result<(), String> {
    let dir = match data {
        Some(d) => d,
        None => data_dir::default_data_dir()?,
    };
    let dir = std::path::absolute(&dir).map_err(|e| format!("cannot use the folder: {e}"))?;
    let opened = data_dir::open(&dir)?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("cannot start the runtime: {e}"))?;
    let me = std::env::current_exe().map_err(|e| format!("cannot find this program: {e}"))?;
    let host = host.map(|(h, c)| (h.as_str(), c.as_str()));
    let again = runtime
        .block_on(async { anybot_server::join(opened.path(), host, stop_signal()).await })?;
    if again {
        // updated to the host's version (FR-set-27): the new program goes on as the hand of this folder
        drop(runtime);
        drop(opened);
        let args = ["join".into(), "--data".into(), dir.into_os_string()];
        return restart::start_with(&me, &args);
    }
    Ok(())
}

/// Read a setting, turning errors into a message.
fn setting(
    runtime: &tokio::runtime::Runtime,
    db: &anybot_store::Db,
    key: &str,
) -> Result<serde_json::Value, String> {
    runtime
        .block_on(db.get_setting(key, anybot_store::ViewCtx::default()))
        .map(|(v, _)| v)
        .map_err(|e| format!("cannot read setting {key}: {e}"))
}

/// Start the HTTP server and block until a stop signal arrives or a restart is
/// asked for; true for a restart.
fn serve_forever(
    db: &anybot_store::Db,
    dir: &std::path::Path,
    me: &std::path::Path,
) -> Result<bool, String> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("cannot start the runtime: {e}"))?;
    let bind = setting(&runtime, db, "server.bind")?;
    let port = setting(&runtime, db, "server.port")?;
    let bind = bind.as_str().unwrap_or("0.0.0.0").to_owned();
    let port = port
        .as_u64()
        .and_then(|p| u16::try_from(p).ok())
        .unwrap_or(7700);
    runtime.block_on(async {
        let left = anybot_server::end_leftover_commands(db).await;
        if left > 0 {
            eprintln!("ended {left} command(s) left running by the last run");
        }
        let (listener, got) = anybot_server::bind(&bind, port)
            .await
            .map_err(|e| format!("cannot listen on {bind}:{port}: {e}"))?;
        if got != port {
            eprintln!("port {port} is taken, using {got}");
        }
        // Listen for stop signals before telling anyone the url, so a stop
        // sent right after start ends the server cleanly.
        let stop = stop_signal();
        println!(
            "{} data dir: {}, url http://{bind}:{got}",
            anybot_core::PRODUCT_NAME,
            dir.display()
        );
        let state =
            anybot_server::AppState::new(db.clone(), anybot_store::Vault::for_data_dir(dir));
        state.run().set_listening(&bind, got);
        state.run().set_exe(me.to_path_buf());
        anybot_server::serve(listener, state.clone(), stop)
            .await
            .map_err(|e| format!("server stopped: {e}"))?;
        let again = state.run().restart_wanted();
        if again {
            state.wind_down().await;
        }
        Ok(again)
    })
}

/// Installs the SIGINT and SIGTERM handlers now; the future resolves on either.
#[cfg(unix)]
fn stop_signal() -> impl std::future::Future<Output = ()> {
    use tokio::signal::unix::{SignalKind, signal};
    let term = signal(SignalKind::terminate());
    let int = signal(SignalKind::interrupt());
    async move {
        match (term, int) {
            (Ok(mut term), Ok(mut int)) => {
                tokio::select! {
                    _ = term.recv() => {}
                    _ = int.recv() => {}
                }
            }
            _ => {
                let _ = tokio::signal::ctrl_c().await;
            }
        }
        println!("stop signal received, shutting down");
    }
}

/// The future resolves on Ctrl+C.
#[cfg(not(unix))]
async fn stop_signal() {
    let _ = tokio::signal::ctrl_c().await;
    println!("stop signal received, shutting down");
}

#[cfg(test)]
mod tests {
    #[test]
    fn cargo_run_starts_the_server() {
        // make run uses plain `cargo run`; with more than one binary in this
        // crate it only works while default-run names the server
        assert!(include_str!("../Cargo.toml").contains("default-run = \"anybot\""));
    }

    #[test]
    fn workspace_builds() {
        assert_eq!(anybot_core::PRODUCT_NAME, "AnyBot");
        assert_eq!(anybot_store::name(), "store");
        assert_eq!(anybot_server::FALLBACK_PORTS, 20);
    }
}
