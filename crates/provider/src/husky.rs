//! Test helper: where the real test models (husky, xAI Grok) are and how to log in to them.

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
        let (url, key) = read_pair("husky")?;
        Ok(Self { url, key })
    }
}

/// xAI (Grok), the real model that sees pictures. Files `xai.url`, `xai.key`.
pub struct Xai {
    /// Base URL, e.g. `https://api.x.ai/v1`.
    pub url: String,
    /// The API key. Never print it.
    pub key: String,
}

impl Xai {
    /// A cheap Grok model that takes pictures.
    pub const MODEL: &'static str = "grok-4.20-0309-non-reasoning";

    /// Read the two files; fails with a clear message when missing.
    pub fn load() -> Result<Self, String> {
        let (url, key) = read_pair("xai")?;
        Ok(Self { url, key })
    }
}

fn read_pair(name: &str) -> Result<(String, String), String> {
    let dir = home()?.join(".config/anybot-dev");
    let read = |ext: &str| {
        let file = format!("{name}.{ext}");
        std::fs::read_to_string(dir.join(&file))
            .map(|s| s.trim().to_owned())
            .map_err(|e| format!("real tests need {}/{file}: {e}", dir.display()))
    };
    Ok((read("url")?, read("key")?))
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
