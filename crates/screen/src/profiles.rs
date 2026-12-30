//! The person's own Chromium-family browser may have a profile named like the Bot: a page the Bot opens goes straight
//! into that one, so it does not have to find its way there through the browser's profile menu and cannot end up in
//! another Bot's (INV-screen-15). Which profiles there are, the browser writes in its settings folder.

use std::path::Path;

use serde_json::Value;

/// The settings folders under the home folder, by a word in the program's name.
const FOLDERS: &[(&str, &str)] = if cfg!(target_os = "macos") {
    &[
        ("chromium", "Library/Application Support/Chromium"),
        ("chrome", "Library/Application Support/Google/Chrome"),
        (
            "brave",
            "Library/Application Support/BraveSoftware/Brave-Browser",
        ),
        ("edge", "Library/Application Support/Microsoft Edge"),
    ]
} else {
    &[
        ("chromium", "snap/chromium/common/chromium"),
        ("chromium", ".config/chromium"),
        ("chrome", ".config/google-chrome"),
        ("brave", ".config/BraveSoftware/Brave-Browser"),
        ("edge", ".config/microsoft-edge"),
    ]
};

/// The folder of the profile called `who` in a browser's `Local State`, when just one is.
fn folder_of(state: &Value, who: &str) -> Option<String> {
    let who = who.trim();
    let all = state.get("profile")?.get("info_cache")?.as_object()?;
    let mut named = all.iter().filter(|(_, p)| {
        let name = p.get("name").and_then(Value::as_str);
        !who.is_empty() && name.is_some_and(|n| n.trim() == who)
    });
    let (folder, _) = named.next()?;
    named.next().is_none().then(|| folder.clone())
}

/// The profile of the browser `program` that is called `who`, as `--profile-directory` takes it.
pub(crate) fn named(home: &Path, program: &str, who: &str) -> Option<String> {
    let program = program.to_ascii_lowercase();
    FOLDERS
        .iter()
        .filter(|(word, _)| program.contains(word))
        .find_map(|(_, folder)| {
            let state = std::fs::read(home.join(folder).join("Local State")).ok()?;
            folder_of(&serde_json::from_slice(&state).ok()?, who)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    fn state(names: &[String]) -> Value {
        let all: serde_json::Map<String, Value> = names
            .iter()
            .enumerate()
            .map(|(i, n)| (format!("Profile {i}"), json!({"name": n, "user_name": ""})))
            .collect();
        json!({"profile": {"info_cache": all, "last_used": "Profile 0"}})
    }

    proptest! {
        // INV-screen-15
        #[test]
        fn a_bot_is_only_ever_given_the_one_profile_with_its_name(
            names in proptest::collection::vec("[a-c貓]{0,2}", 0..6),
            who in "[a-c貓]{0,2}",
        ) {
            let alike: Vec<usize> = (0..names.len()).filter(|&i| names[i] == who).collect();
            let want = match alike.as_slice() {
                [one] if !who.is_empty() => Some(format!("Profile {one}")),
                _ => None,
            };
            prop_assert_eq!(folder_of(&state(&names), &who), want);
        }
    }

    #[test]
    fn the_profile_is_looked_for_in_the_browser_that_is_opened() {
        let home = anybot_store::scratch::path("screen-tests", "profiles");
        let (_, folder) = FOLDERS.iter().find(|(w, _)| *w == "chrome").unwrap();
        std::fs::create_dir_all(home.join(folder)).unwrap();
        let text = state(&["Ghost".to_owned()]).to_string();
        std::fs::write(home.join(folder).join("Local State"), text).unwrap();
        let there = Some("Profile 0".to_owned());
        assert_eq!(named(&home, "google-chrome", " Ghost "), there);
        assert_eq!(
            named(&home, "/usr/bin/google-chrome-stable %U", "Ghost"),
            there
        );
        assert_eq!(named(&home, "chromium", "Ghost"), None);
        assert_eq!(named(&home, "firefox", "Ghost"), None);
        assert_eq!(named(&home, "google-chrome", "Sunny"), None);
    }
}
