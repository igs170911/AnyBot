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

/// `PYTHONPATH` for a command when the skills' Python packages were installed
/// in the home folder `home` (FR-set-33): set, never read.
pub fn python_path(home: &std::path::Path) -> Option<(String, String)> {
    let dir = anybot_tools::needs::python_lib_dir(home);
    dir.is_dir()
        .then(|| ("PYTHONPATH".to_owned(), dir.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-set-33
    #[test]
    fn the_skills_python_packages_are_on_the_path_only_once_installed() {
        let home = anybot_store::scratch::path("files-tests", "python-path");
        let _ = std::fs::remove_dir_all(&home);
        assert_eq!(python_path(&home), None);
        let lib = anybot_tools::needs::python_lib_dir(&home);
        std::fs::create_dir_all(&lib).unwrap();
        assert_eq!(
            python_path(&home),
            Some(("PYTHONPATH".to_owned(), lib.display().to_string()))
        );
    }
}
