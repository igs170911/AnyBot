//! Command line parsing. The binary accepts only `--data <dir>` and the
//! subcommands `join` and `reset-password`.

use std::ffi::OsString;
use std::path::PathBuf;

/// What the user asked the binary to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// Run the server, with an optional data directory override.
    Run { data: Option<PathBuf> },
    /// `anybot join [<host> <code>] [--data <dir>]`: this computer becomes a hand of another AnyBot.
    Join {
        /// The host and the pairing code; `None` runs a hand that paired before.
        host: Option<(String, String)>,
        data: Option<PathBuf>,
    },
    /// `anybot reset-password [--data <dir>]`: a new password, set on the host.
    ResetPassword { data: Option<PathBuf> },
}

/// Usage text shown on a bad command line.
pub const USAGE: &str = "usage:
  anybot [--data <dir>]   start (default ~/.local/share/anybot)
  anybot join <host> <code> [--data <dir>]   pair this computer with another AnyBot and work for it
  anybot join [--data <dir>]   work for the AnyBot this folder paired with
  anybot reset-password [--data <dir>]   set a new password (stop AnyBot first)";

/// Parse the arguments (without the program name).
pub fn parse_args<I>(args: I) -> Result<Command, String>
where
    I: IntoIterator<Item = OsString>,
{
    use lexopt::prelude::*;
    let mut parser = lexopt::Parser::from_args(args);
    let mut data = None;
    let mut sub: Option<&'static str> = None;
    let mut words: Vec<String> = Vec::new();
    while let Some(arg) = parser.next().map_err(|e| e.to_string())? {
        match arg {
            Long("data") if data.is_none() => {
                data = Some(PathBuf::from(parser.value().map_err(|e| e.to_string())?));
            }
            Value(v) if sub.is_none() => {
                sub = Some(match v.to_str() {
                    Some("join") => "join",
                    Some("reset-password") => "reset-password",
                    _ => return Err(format!("unknown argument: {}", v.to_string_lossy())),
                });
            }
            Value(v) if sub == Some("join") && words.len() < 2 => {
                words.push(v.to_string_lossy().into_owned());
            }
            Long(name) => return Err(format!("unknown argument: --{name}")),
            Short(c) => return Err(format!("unknown argument: -{c}")),
            Value(v) => return Err(format!("unexpected argument: {}", v.to_string_lossy())),
        }
    }
    Ok(match (sub, words.as_slice()) {
        (Some("reset-password"), _) => Command::ResetPassword { data },
        (Some("join"), []) => Command::Join { host: None, data },
        (Some("join"), [host, code]) => Command::Join {
            host: Some((host.clone(), code.clone())),
            data,
        },
        (Some("join"), _) => return Err("join takes a host and a code, both or neither".into()),
        _ => Command::Run { data },
    })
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
        assert!(parse(&["join", "onlyhost"]).is_err());
        assert!(parse(&["join", "a", "b", "c"]).is_err());
    }

    // FR-set-2
    #[test]
    fn data_flag_and_subcommands_parse() {
        assert_eq!(parse(&[]), Ok(Command::Run { data: None }));
        assert_eq!(
            parse(&["--data", "d"]),
            Ok(Command::Run {
                data: Some("d".into())
            })
        );
        assert_eq!(
            parse(&["join"]),
            Ok(Command::Join {
                host: None,
                data: None
            })
        );
        assert_eq!(
            parse(&["join", "10.0.0.2", "123456", "--data", "d"]),
            Ok(Command::Join {
                host: Some(("10.0.0.2".into(), "123456".into())),
                data: Some("d".into())
            })
        );
        assert_eq!(
            parse(&["reset-password"]),
            Ok(Command::ResetPassword { data: None })
        );
        for args in [
            &["reset-password", "--data", "d"][..],
            &["--data", "d", "reset-password"][..],
        ] {
            assert_eq!(
                parse(args),
                Ok(Command::ResetPassword {
                    data: Some("d".into())
                })
            );
        }
        assert!(parse(&["reset-password", "--data", "a", "--data", "b"]).is_err());
        assert!(parse(&["reset-password", "join"]).is_err());
    }
}
