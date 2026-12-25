//! What the model is told when the person put the project's files back: with their next message,
//! so earlier messages never change and the prompt stays cacheable.

use anybot_provider::Part;
use anybot_store::Event;
use serde_json::Value;

/// Files named, at most.
const NAMED: usize = 20;

/// The files put back since the last message of the person.
#[derive(Default)]
pub(super) struct Rewound(Vec<String>);

impl Rewound {
    /// Keep the files of a `project.restored` event; an undo is the same to the model: they changed.
    pub(super) fn note(&mut self, e: &Event) {
        let v: Value = serde_json::from_str(&e.data.body).unwrap_or(Value::Null);
        for f in v["files"].as_array().into_iter().flatten() {
            if let Some(f) = f.as_str()
                && !self.0.iter().any(|x| x == f)
            {
                self.0.push(f.to_owned());
            }
        }
    }

    /// The part that goes with the person's message now.
    pub(super) fn take(&mut self) -> Option<Part> {
        let files = std::mem::take(&mut self.0);
        let named: Vec<&str> = files.iter().take(NAMED).map(String::as_str).collect();
        (!files.is_empty()).then(|| Part::Text(crate::code_words::rewound(&named, files.len())))
    }
}

#[cfg(test)]
mod tests {
    use anybot_store::NewEvent;
    use serde_json::json;

    use super::*;

    fn ev(files: &[&str]) -> Event {
        Event {
            seq: 1,
            at_ms: 0,
            data: NewEvent::new(
                "project.restored",
                "system",
                json!({ "files": files }).to_string(),
            ),
        }
    }

    #[test]
    fn the_next_message_names_each_file_once_and_the_one_after_says_nothing() {
        let mut r = Rewound::default();
        assert!(r.take().is_none());
        r.note(&ev(&["a.rs", "b.rs"]));
        r.note(&ev(&["b.rs"]));
        let Some(Part::Text(t)) = r.take() else {
            panic!("nothing said")
        };
        assert!(t.contains("a.rs、b.rs") && t.contains("2 個檔案"), "{t}");
        assert!(r.take().is_none());
    }
}
