//! Property tests for the fixed picture-handling bugs (#689).

use super::attach::{rejects_images, without_images};
use anybot_provider::{ErrorKind, Message, Part, ProviderError, Role};
use proptest::prelude::*;

const WORDS: [&str; 7] = [
    "multimodal",
    "multi-modal",
    "vision",
    "image(s)",
    "image input",
    "support image",
    "images are not supported",
];

fn part() -> impl Strategy<Value = Part> {
    prop_oneof![
        "[a-z ]{0,8}".prop_map(Part::Text),
        ("[a-z]{1,6}", any::<bool>()).prop_map(|(n, tool)| Part::Image {
            name: if tool { format!("shot:{n}") } else { n },
            mime: "image/png".to_owned(),
            data: vec![1, 2, 3],
        }),
    ]
}

proptest! {
    // bug: 266ea24d
    #[test]
    fn a_400_that_does_not_say_pictures_is_an_ordinary_error(said in "[a-z0-9 ,.]{0,60}") {
        let lower = said.to_lowercase();
        prop_assume!(!WORDS.iter().any(|w| lower.contains(w)));
        let mut e = ProviderError::http(ErrorKind::Other, 400);
        e.message = anybot_core::coded(
            "provider_said",
            &[("what", &anybot_core::flat(&e.message)), ("said", &said)],
        );
        prop_assert!(!rejects_images(&e));
    }

    // bug: 266ea24d
    #[test]
    fn a_400_that_says_the_model_takes_no_pictures_marks_it(
        pre in "[a-z ]{0,20}", pick in 0usize..7, post in "[a-z ]{0,20}",
    ) {
        let said = format!("{pre}{}{post}", WORDS[pick]);
        let base = ProviderError::http(ErrorKind::Other, 400);
        let e = ProviderError {
            kind: ErrorKind::Other,
            message: anybot_core::coded("provider_said", &[("what", &base.message), ("said", &said)]),
        };
        prop_assert!(rejects_images(&e));
    }

    // bug: b343959e
    #[test]
    fn pictures_a_tool_took_leave_without_a_word_and_the_persons_become_notes(
        msgs in proptest::collection::vec(proptest::collection::vec(part(), 0..5), 0..4),
    ) {
        let input: Vec<Message> = msgs
            .into_iter()
            .map(|content| Message { role: Role::User, content })
            .collect();
        let out = without_images(&input);
        for (a, b) in input.iter().zip(&out) {
            prop_assert!(!b.has_image());
            let kept: Vec<&Part> = a.content.iter()
                .filter(|p| !matches!(p, Part::Image { name, .. } if name.starts_with("shot:")))
                .collect();
            prop_assert_eq!(b.content.len(), kept.len());
            for p in &b.content {
                if let Part::Text(t) = p {
                    prop_assert!(!t.contains("shot:"));
                }
            }
        }
    }
}
