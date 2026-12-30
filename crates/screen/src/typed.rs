//! Whether what was typed into a field is in it (#564, M4-28.2): checked on the look read behind the action's back, so
//! it costs the action nothing; a field without the text is told with the next action or look, as a failure.

use crate::backend::{Element, Shot};

/// A typed text waiting for the next full look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Typed {
    /// The key of the field it was typed into.
    pub field: String,
    pub text: String,
}

/// Roles of fields whose value the desktop tells (a password's value it hides, a document's text it does not list).
fn holds_text(e: &Element) -> bool {
    let role = e.role.to_lowercase();
    !role.contains("password")
        && (role.contains("entry")
            || role.contains("text field")
            || role.contains("text box")
            || role == "text"
            || role.contains("search"))
}

/// `text` as it is compared with what a field tells: a field of several lines tells them on one, one for a phone
/// number or an amount writes its own separators, one for codes writes capitals. A dot and a leading minus change what
/// a number is, so they count.
fn plain(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        let between = c == '-' && out.chars().last().is_some_and(char::is_alphanumeric);
        if !(c.is_whitespace() || between || matches!(c, ',' | '(' | ')' | '/')) {
            out.extend(c.to_lowercase());
        }
    }
    out
}

/// Whether `combo` is Enter, which ends what is typed in a field.
pub(crate) fn submits(combo: &str) -> bool {
    crate::keys::parse_combo(combo).is_some_and(|c| c.keysym == 0xff0d)
}

/// The text that did not get into its field, when the look shows that field and it lacks it; `None` when it is there or
/// the look cannot tell (the field is gone, is not one whose value is told, or tells no value).
pub(crate) fn missing(t: &Typed, shot: &Shot) -> Option<String> {
    let field = shot.elements.iter().find(|e| e.key == t.field)?;
    let want = plain(&t.text);
    // typed with Enter at its end it is done with: an address bar then shows the page's address in its own way
    if want.is_empty() || t.text.ends_with('\n') {
        return None;
    }
    // an empty value says nothing: cua-driver does not tell the text of a browser's or GTK's field at all (#538, measured)
    // unless the text is in another field: the click did not move the focus and the words replaced what the field
    // before held (Grok's 「Re: 週會」 for 主旨 went over 收件人, 12-11)
    let elsewhere = shot
        .elements
        .iter()
        .any(|e| e.key != t.field && holds_text(e) && plain(e.text()) == want);
    let told = !field.value.is_empty() || elsewhere;
    (told && holds_text(field) && !plain(field.text()).contains(&want)).then(|| t.text.clone())
}

#[cfg(test)]
mod bug_props_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::App;
    use crate::frame::Frame;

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

    // 1 of 5 addresses of 12-30 was told as 「沒有進到欄位裡」 although the page had opened
    #[test]
    fn an_address_entered_is_not_told_as_missing_when_the_bar_shows_it_in_its_own_way() {
        let bar = shot("entry", "threads.com/search?q=防踢被");
        let address = "https://www.threads.com/search?q=%E9%98%B2%E8%B8%A2%E8%A2%AB";
        assert_eq!(missing(&typed(&format!("{address}\n")), &bar), None);
        assert_eq!(missing(&typed(address), &bar).as_deref(), Some(address));
        assert!(submits("Return") && submits("ctrl+Enter") && !submits("Tab"));
    }

    // FR-scr-5
    #[test]
    fn a_field_without_what_was_typed_is_told_and_one_with_it_or_that_cannot_tell_is_not() {
        assert_eq!(
            missing(&typed("王小明"), &shot("entry", "abc")).as_deref(),
            Some("王小明")
        );
        assert_eq!(missing(&typed("王小明"), &shot("entry", "")), None);
        assert_eq!(missing(&typed("王小明"), &shot("entry", "王小明")), None);
        assert_eq!(
            missing(&typed("ming@x.test"), &shot("text field", "a ming@x.test")),
            None
        );
        assert_eq!(missing(&typed("secret"), &shot("password text", "")), None);
        assert_eq!(missing(&typed("x"), &shot("paragraph", "")), None);
        let gone = Typed {
            field: "other".into(),
            text: "x".into(),
        };
        assert_eq!(missing(&gone, &shot("entry", "")), None);
    }
}
