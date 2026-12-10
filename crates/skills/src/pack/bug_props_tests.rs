//! Property tests for the fixed skill-file checks (#689).

use super::{Incoming, pack};
use crate::Error;
use anybot_core::{Lang, render_coded};
use proptest::prelude::*;

const MD: &str = "---\nname: a\ndescription: d\n---\nbody";

fn path() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        prop_oneof![
            "[a-z]{1,4}",
            Just("..".to_owned()),
            Just(".".to_owned()),
            Just(String::new()),
            Just(".hidden".to_owned()),
            Just("a.pem".to_owned()),
            Just("my-credentials.json".to_owned()),
            Just("x\\y".to_owned()),
        ],
        1..4,
    )
    .prop_flat_map(|parts| (Just(parts), any::<bool>()))
    .prop_map(|(parts, abs)| format!("{}{}", if abs { "/" } else { "" }, parts.join("/")))
}

proptest! {
    // bug: 19a52d96
    #[test]
    fn every_refused_path_says_why_in_both_languages_and_names_the_path(
        p in path(), symlink in any::<bool>(), twice in any::<bool>(),
    ) {
        let mut files = vec![Incoming::new("SKILL.md", MD)];
        let mut f = Incoming::new(&p, "x");
        f.symlink = symlink;
        files.push(f);
        if twice {
            files.push(Incoming::new(&p, "y"));
        }
        match pack(files) {
            Ok(_) => {
                // what is let in is a plain relative path
                prop_assert!(!p.starts_with('/') && !p.contains('\\'));
                prop_assert!(p.split('/').all(|s| !s.is_empty() && !s.starts_with('.')));
                prop_assert!(!twice && !symlink);
            }
            Err(Error::Bad(coded)) => {
                for lang in [Lang::ZhTw, Lang::En] {
                    let said = render_coded(lang, &coded);
                    prop_assert!(!said.starts_with("err."), "{said}");
                    prop_assert!(said.contains(&p), "{said}");
                    // the reason is words, not the raw code in brackets
                    for raw in ["absolute", "outside", "hidden", "secret", "symlink", "twice"] {
                        prop_assert!(!said.contains(&format!("（{raw}）")) && !said.contains(&format!("({raw})")), "{said}");
                    }
                }
            }
            Err(_) => {}
        }
    }
}
