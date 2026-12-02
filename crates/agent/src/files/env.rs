//! The environment of a command: key-like variables are taken out (FR-files-5).

use anybot_store::{Db, ViewCtx};

/// Names of the variables to remove, from the `files.env_strip` setting.
pub async fn stripped(db: &Db) -> Vec<String> {
    let ctx = ViewCtx {
        bot: None,
        device: None,
    };
    let list = db
        .get_setting("files.env_strip", ctx)
        .await
        .ok()
        .and_then(|(v, _)| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    let words: Vec<&str> = list
        .split(',')
        .map(str::trim)
        .filter(|w| !w.is_empty())
        .collect();
    // the one place that looks at the environment: to know what to take away
    std::env::vars_os()
        .filter_map(|(k, _)| k.into_string().ok())
        .filter(|k| words.iter().any(|w| k.contains(w)))
        .collect()
}
