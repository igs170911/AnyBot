//! The `anybot` executable.

mod cli;
mod data_dir;

use std::path::PathBuf;
use std::process::ExitCode;

use cli::Command;

fn main() -> ExitCode {
    match run(std::env::args_os().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::FAILURE
        }
    }
}

fn run<I>(args: I) -> Result<(), String>
where
    I: IntoIterator<Item = std::ffi::OsString>,
{
    let command = cli::parse_args(args).map_err(|e| format!("{e}\n{}", cli::USAGE))?;
    match command {
        Command::Join | Command::ResetPassword => Err("還沒做".to_string()),
        Command::Run { data } => {
            let dir: PathBuf = match data {
                Some(d) => d,
                None => data_dir::default_data_dir()?,
            };
            let opened = data_dir::open(&dir)?;
            println!(
                "{} 資料夾：{}，網址 http://{}",
                anybot_core::PRODUCT_NAME,
                opened.path().display(),
                anybot_server::LISTEN_ADDR
            );
            serve_forever()
        }
    }
}

/// Start the HTTP server and block until it stops.
fn serve_forever() -> Result<(), String> {
    let addr = anybot_server::LISTEN_ADDR
        .parse()
        .map_err(|e| format!("監聽位址不正確：{e}"))?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("無法啟動執行環境：{e}"))?;
    runtime
        .block_on(anybot_server::serve(addr))
        .map_err(|e| format!("伺服器停止：{e}"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn workspace_builds() {
        assert_eq!(anybot_core::PRODUCT_NAME, "AnyBot");
        assert_eq!(anybot_store::name(), "store");
        assert!(anybot_server::LISTEN_ADDR.ends_with(":7700"));
    }
}
