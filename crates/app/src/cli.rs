//! Command line parsing. The binary accepts only `--data <dir>` and the
//! subcommands `join` and `reset-password`.

use std::ffi::OsString;
use std::path::PathBuf;

/// What the user asked the binary to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// Run the server, with an optional data directory override.
    Run { data: Option<PathBuf> },
    /// `anybot join` (not implemented yet).
    Join,
    /// `anybot reset-password` (not implemented yet).
    ResetPassword,
}

/// Usage text shown on a bad command line.
pub const USAGE: &str = "usage:
  anybot [--data <dir>]   start (default ~/.local/share/anybot)
  anybot join
  anybot reset-password";

/// Parse the arguments (without the program name).
pub fn parse_args<I>(args: I) -> Result<Command, String>
where
    I: IntoIterator<Item = OsString>,
{
    use lexopt::prelude::*;
    let mut parser = lexopt::Parser::from_args(args);
    let mut data = None;
    let mut sub: Option<Command> = None;
    while let Some(arg) = parser.next().map_err(|e| e.to_string())? {
        match arg {
            Long("data") if sub.is_none() => {
                data = Some(PathBuf::from(parser.value().map_err(|e| e.to_string())?));
            }
            Value(v) if sub.is_none() && data.is_none() => {
                sub = Some(match v.to_str() {
                    Some("join") => Command::Join,
                    Some("reset-password") => Command::ResetPassword,
                    _ => return Err(format!("unknown argument: {}", v.to_string_lossy())),
                });
            }
            Long(name) => return Err(format!("unknown argument: --{name}")),
            Short(c) => return Err(format!("unknown argument: -{c}")),
            Value(v) => return Err(format!("unexpected argument: {}", v.to_string_lossy())),
        }
    }
    Ok(sub.unwrap_or(Command::Run { data }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Command, String> {
        parse_args(args.iter().map(OsString::from))
    }

    #[test]
    fn unknown_flag_is_refused() {
        assert!(parse(&["--port", "1"]).is_err());
        assert!(parse(&["-x"]).is_err());
        assert!(parse(&["stuff"]).is_err());
        assert!(parse(&["join", "--data", "x"]).is_err());
    }

    #[test]
    fn data_flag_and_subcommands_parse() {
        assert_eq!(parse(&[]), Ok(Command::Run { data: None }));
        assert_eq!(
            parse(&["--data", "d"]),
            Ok(Command::Run {
                data: Some("d".into())
            })
        );
        assert_eq!(parse(&["join"]), Ok(Command::Join));
        assert_eq!(parse(&["reset-password"]), Ok(Command::ResetPassword));
    }
}
