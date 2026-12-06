//! `anybot reset-password [--data <dir>]` (FR-set-2; spec 16 「忘記密碼」):
//! run on the host, with AnyBot stopped. Asks for the new password twice,
//! without showing it on a terminal, then every device has to log in again.
//! Only someone on this computer, with access to the data folder, can do it.

use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use super::data_dir;

/// Turn the terminal's echo on or off (`stty`, as the old app did); `false`
/// when there is no terminal to change.
fn echo(on: bool) -> bool {
    Command::new("stty")
        .arg(if on { "echo" } else { "-echo" })
        .stdin(Stdio::inherit())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// One line from `input`, asked with `prompt`; not shown when it is typed.
fn ask(input: &mut impl BufRead, prompt: &str) -> Result<String, String> {
    eprint!("{prompt}");
    let _ = std::io::stderr().flush();
    let hidden = std::io::stdin().is_terminal() && echo(false);
    let mut line = String::new();
    let read = input.read_line(&mut line);
    if hidden {
        echo(true);
        eprintln!();
    }
    match read {
        Ok(0) => Err("no password given, nothing changed".into()),
        Ok(_) => Ok(line.trim_end_matches(['\n', '\r']).to_owned()),
        Err(e) => Err(format!("cannot read the password: {e}")),
    }
}

/// Set a new password for the AnyBot whose data is in `dir`.
pub fn reset_password(dir: &Path) -> Result<(), String> {
    if !dir.join("anybot.db").is_file() {
        return Err(format!("no AnyBot data in {}", dir.display()));
    }
    // the lock: a running AnyBot would keep logged-in devices in memory
    let opened = data_dir::open(dir)?;
    let db = anybot_store::Db::open(opened.path())
        .map_err(|e| format!("cannot open the database: {e}"))?;
    let mut input = std::io::stdin().lock();
    let first = ask(&mut input, "New password: ")?;
    if ask(&mut input, "Type it again: ")? != first {
        return Err("the two passwords differ, nothing changed".into());
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("cannot start the runtime: {e}"))?;
    let out = runtime
        .block_on(anybot_server::reset_password(&db, &first))
        .map_err(|e| format!("{e}, nothing changed"))?;
    println!("Password changed. {out} device(s) logged out; log in with the new password.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reader that cannot read.
    struct Broken;
    impl std::io::Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("closed"))
        }
    }

    #[test]
    fn a_line_is_read_without_its_line_end() {
        let mut input = std::io::Cursor::new(b"secret pw\r\nnext\n".to_vec());
        assert_eq!(ask(&mut input, "").unwrap(), "secret pw");
        assert_eq!(ask(&mut input, "").unwrap(), "next");
    }

    #[test]
    fn no_input_or_a_broken_input_changes_nothing() {
        let mut empty = std::io::Cursor::new(Vec::new());
        assert!(ask(&mut empty, "").unwrap_err().contains("nothing changed"));
        let mut broken = std::io::BufReader::new(Broken);
        assert!(ask(&mut broken, "").unwrap_err().contains("cannot read"));
    }

    #[test]
    fn echo_can_only_be_switched_on_a_terminal() {
        // `stty echo` works exactly when stdin is a terminal; turning echo on is harmless
        assert_eq!(echo(true), std::io::stdin().is_terminal());
    }

    #[test]
    fn a_folder_without_data_is_refused() {
        let dir = std::path::PathBuf::from("/nonexistent/anybot-data");
        let err = reset_password(&dir).unwrap_err();
        assert!(err.contains("no AnyBot data"), "{err}");
    }
}
