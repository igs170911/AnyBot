//! Property tests for the fixed typed-text check (#689).

use super::{Typed, missing};
use crate::backend::{App, Element, Shot};
use crate::frame::Frame;
use proptest::prelude::*;

fn shot(role: &str, value: &str) -> Shot {
    Shot {
        frame: Frame::new(4, 4, [0; 4]),
        elements: vec![Element {
            key: "f".into(),
            role: role.into(),
            value: value.into(),
            ..Element::default()
        }],
        front: App::default(),
    }
}

fn typed(text: &str) -> Typed {
    Typed {
        field: "f".into(),
        text: text.into(),
    }
}

fn field_role() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        Just("entry"),
        Just("text field"),
        Just("text"),
        Just("search box")
    ]
}

proptest! {
    // bug: 98896419
    #[test]
    fn a_field_that_tells_no_value_is_never_reported_as_missing_the_text(
        role in field_role(), text in "[a-z0-9 ]{0,12}",
    ) {
        prop_assert_eq!(missing(&typed(&text), &shot(role, "")), None);
    }

    // bug: 98896419
    #[test]
    fn a_field_with_a_value_is_missing_the_text_exactly_when_it_does_not_contain_it(
        role in field_role(), text in "[a-z]{1,6}", value in "[a-z]{1,10}",
    ) {
        let got = missing(&typed(&text), &shot(role, &value));
        if value.contains(text.trim()) {
            prop_assert_eq!(got, None);
        } else {
            prop_assert_eq!(got, Some(text));
        }
    }
}

proptest! {
    // bug: the click on 主旨 did not take the focus and Ctrl+A replaced 收件人 with the words; the target field tells no
    // value (a browser's), so the miss went unsaid (Grok's webmail, 12-11)
    #[test]
    fn words_that_went_into_another_field_are_told_missing(text in "[a-zA-Z0-9 :]{1,20}") {
        prop_assume!(!text.trim().is_empty());
        let mut s = shot("entry", "");
        s.elements.push(Element {
            key: "before".into(),
            role: "entry".into(),
            value: text.clone(),
            ..Element::default()
        });
        let t = Typed { field: "f".into(), text: text.clone() };
        prop_assert_eq!(missing(&t, &s), Some(text));
    }
}
