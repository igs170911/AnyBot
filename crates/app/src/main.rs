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
                "{} 資料夾：{}",
                anybot_core::PRODUCT_NAME,
                opened.path().display()
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn workspace_builds() {
        assert_eq!(anybot_core::PRODUCT_NAME, "AnyBot");
        assert_eq!(anybot_store::name(), "store");
        assert_eq!(anybot_server::name(), "server");
    }
}
