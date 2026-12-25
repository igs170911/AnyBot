//! What a sandboxed command is closed to, as it travels on the launcher's command line.

use std::ffi::OsString;
use std::path::PathBuf;

use super::words;

/// Patterns the command may neither read nor write, with the folders the
/// wildcard ones are searched in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spec {
    /// Unreadable (gate patterns, `~` and `{workdir}` already filled in).
    pub deny_read: Vec<String>,
    /// Unwritable.
    pub deny_write: Vec<String>,
    /// The Bot's work folder (read and written as a whole when nothing is denied in it).
    pub work: PathBuf,
    /// The home folder.
    pub home: PathBuf,
    /// The box: written only in the work folder and a few places builds need, and no network.
    pub boxed: bool,
}

impl Spec {
    /// Whether nothing is closed (then no sandbox is needed).
    pub fn is_open(&self) -> bool {
        self.deny_read.is_empty() && self.deny_write.is_empty()
    }

    /// As launcher arguments: `-R pat`, `-W pat`, `-C work`, `-H home`, `-B yes` for the box.
    pub fn to_args(&self) -> Vec<String> {
        let mut v = Vec::new();
        for (flag, list) in [("-R", &self.deny_read), ("-W", &self.deny_write)] {
            for p in list {
                v.push(flag.to_owned());
                v.push(p.clone());
            }
        }
        for (flag, p) in [("-C", &self.work), ("-H", &self.home)] {
            v.push(flag.to_owned());
            v.push(p.to_string_lossy().into_owned());
        }
        if self.boxed {
            v.extend(["-B".to_owned(), "yes".to_owned()]);
        }
        v
    }

    /// Read back: the spec, then the program and its arguments (after `--`).
    pub fn from_args(args: &[OsString]) -> Result<(Self, Vec<OsString>), String> {
        let mut spec = Self::default();
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if a == "--" {
                let rest: Vec<OsString> = it.cloned().collect();
                if rest.is_empty() {
                    return Err(words::NO_PROGRAM.to_owned());
                }
                return Ok((spec, rest));
            }
            let flag = a.to_string_lossy().into_owned();
            let value = it
                .next()
                .ok_or_else(|| words::missing_value(&flag))?
                .to_string_lossy()
                .into_owned();
            match flag.as_str() {
                "-R" => spec.deny_read.push(value),
                "-W" => spec.deny_write.push(value),
                "-C" => spec.work = PathBuf::from(value),
                "-H" => spec.home = PathBuf::from(value),
                "-B" => spec.boxed = value == "yes",
                _ => return Err(words::unknown_flag(&flag)),
            }
        }
        Err(words::NO_SEPARATOR.to_owned())
    }
}
