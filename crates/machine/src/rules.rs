//! What the host tells a hand to keep closed to the commands it runs there (FR-files-6, FR-gate-18).
//!
//! The host sends the 「block」 file rules with each call, patterns as written;
//! the hand fills in its own home and work folder and always closes its own
//! data folder, then starts the command in its own sandbox (the same program).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anybot_core::{SandboxRules, expand_pattern};
use anybot_tools::Closed;

use crate::hub::lock;

/// What is closed for one Bot: the patterns as the sandbox sees them, and as the rules wrote them.
#[derive(Default)]
struct Mine {
    rules: SandboxRules,
    names: Vec<(String, String)>,
}

/// The closed paths of a hand, per Bot, as of the last call the host sent for it.
pub struct HandRules {
    own: PathBuf,
    home: PathBuf,
    by_bot: Mutex<HashMap<i64, Mine>>,
}

impl std::fmt::Debug for HandRules {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HandRules")
    }
}

impl HandRules {
    /// Rules for a hand whose data folder is `own`; `~` means `home`.
    pub fn new(own: &Path, home: PathBuf) -> Self {
        Self {
            own: own.to_path_buf(),
            home,
            by_bot: Mutex::default(),
        }
    }

    /// The pattern that closes this hand's own data folder.
    fn own_pattern(&self) -> String {
        format!("{}/**", self.own.to_string_lossy().trim_end_matches('/'))
    }

    /// The host sent `sent` (patterns as written) for `bot_id`, whose work folder here is `work`.
    pub(crate) fn set(&self, bot_id: i64, sent: &SandboxRules, work: &Path) {
        let own = self.own_pattern();
        let mut mine = Mine::default();
        mine.rules.deny_read.push(own.clone());
        mine.rules.deny_write.push(own.clone());
        mine.names
            .push((self.own.to_string_lossy().into_owned(), own));
        for (list, out, named) in [
            (&sent.deny_read, &mut mine.rules.deny_read, true),
            (&sent.deny_write, &mut mine.rules.deny_write, false),
        ] {
            for raw in list {
                let pattern = expand_pattern(raw, &self.home, work);
                if !out.contains(&pattern) {
                    out.push(pattern.clone());
                }
                let pair = (raw.clone(), pattern);
                if named || !mine.names.contains(&pair) {
                    mine.names.push(pair);
                }
            }
        }
        mine.names.dedup();
        lock(&self.by_bot).insert(bot_id, mine);
    }

    fn mine(&self, bot_id: i64) -> (SandboxRules, Vec<(String, String)>) {
        match lock(&self.by_bot).get(&bot_id) {
            Some(m) => (m.rules.clone(), m.names.clone()),
            None => {
                let own = self.own_pattern();
                let rules = SandboxRules {
                    deny_read: vec![own.clone()],
                    deny_write: vec![own.clone()],
                };
                (rules, vec![(self.own.to_string_lossy().into_owned(), own)])
            }
        }
    }
}

impl Closed for HandRules {
    fn closed(&self, bot_id: i64) -> SandboxRules {
        self.mine(bot_id).0
    }

    fn names(&self, bot_id: i64) -> Vec<(String, String)> {
        self.mine(bot_id).1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-files-6
    #[test]
    fn the_hand_fills_in_its_own_folders_and_always_closes_its_own_data() {
        let rules = HandRules::new(Path::new("/d/hand/"), "/home/me".into());
        let before = rules.closed(7);
        assert_eq!(before.deny_read, ["/d/hand/**"]);
        let sent = SandboxRules {
            deny_read: vec!["~/.ssh/**".into(), "{workdir}/private/**".into()],
            deny_write: vec!["~/.ssh/**".into()],
        };
        rules.set(7, &sent, Path::new("/home/me/AnyBot/bot"));
        let now = rules.closed(7);
        assert_eq!(
            now.deny_read,
            [
                "/d/hand/**",
                "/home/me/.ssh/**",
                "/home/me/AnyBot/bot/private/**"
            ]
        );
        assert_eq!(now.deny_write, ["/d/hand/**", "/home/me/.ssh/**"]);
        assert!(
            rules
                .names(7)
                .contains(&("~/.ssh/**".to_owned(), "/home/me/.ssh/**".to_owned()))
        );
        // another Bot is not told
        assert_eq!(rules.closed(8).deny_read, ["/d/hand/**"]);
    }
}
