//! Test helper: where the real test model (husky) is and how to log in to it.

use std::path::PathBuf;

/// The real OpenAI-compatible test model server. Its address and key come
/// from `~/.config/anybot-dev/husky.url` and `husky.key`, never from the repo.
pub struct Husky {
    /// Base URL, e.g. `http://host:8880/v1`.
    pub url: String,
    /// The API key. Never print it.
    pub key: String,
}

impl Husky {
    /// Model that answers fast and takes tools.
    pub const MODEL: &'static str = "husky";

    /// Read the two files; the error says which one is missing. There is no
    /// fallback to a fake: a test that needs husky fails without it.
    pub fn load() -> Result<Self, String> {
        let dir = home()?.join(".config/anybot-dev");
        let read = |name: &str| {
            std::fs::read_to_string(dir.join(name))
                .map(|s| s.trim().to_owned())
                .map_err(|e| format!("real husky tests need {}/{name}: {e}", dir.display()))
        };
        Ok(Self {
            url: read("husky.url")?,
            key: read("husky.key")?,
        })
    }
}

fn home() -> Result<PathBuf, String> {
    std::env::home_dir().ok_or_else(|| "no home directory".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_is_named_in_the_error() {
        let e = Husky::load().err().unwrap_or_default();
        // on a machine with the files this is empty; otherwise it names one
        assert!(e.is_empty() || e.contains("husky."));
    }
}
