//! Unit tests for `events`.
use std::collections::HashSet;

use super::*;

// NFR-act-7
#[test]
fn every_kind_is_listed_once_with_a_version() {
    let mut seen = HashSet::new();
    for d in EVENTS {
        assert!(seen.insert(d.kind), "{} is listed twice", d.kind);
        assert!(d.version >= 1, "{} has no version", d.kind);
        assert!(!d.doc.is_empty(), "{} has no description", d.kind);
        let mut names = HashSet::new();
        for f in d.fields {
            assert!(names.insert(f.name), "{}: field {} twice", d.kind, f.name);
        }
    }
}

#[test]
fn an_unknown_kind_is_refused() {
    assert_eq!(
        check_event("made.up", "{}"),
        Err(EventError::Unknown("made.up".into()))
    );
}

#[test]
fn a_body_is_checked_against_its_fields() {
    let ok = r#"{"id":"c1","name":"shell","args":{"command":"ls"}}"#;
    assert!(check_event("tool.call", ok).is_ok());
    let extra = r#"{"id":"c1","name":"shell","args":{},"surprise":1}"#;
    assert!(matches!(
        check_event("tool.call", extra),
        Err(EventError::Extra(_, f)) if f == "surprise"
    ));
    let wrong = r#"{"id":5,"name":"shell","args":{}}"#;
    assert!(matches!(
        check_event("tool.call", wrong),
        Err(EventError::Type(_, f, Ty::Str)) if f == "id"
    ));
    assert!(matches!(
        check_event("tool.call", "[]"),
        Err(EventError::NotObject(_))
    ));
}

#[test]
fn nullable_and_optional_fields() {
    const FIELDS: [Field; 3] = [f("a", Ty::Int), null("b", Ty::Str), opt("c", Ty::Bool)];
    let d = EventDef {
        kind: "x.y",
        version: 1,
        doc: "test",
        fields: &FIELDS,
    };
    let obj = |s: &str| serde_json::from_str::<Value>(s).unwrap();
    let ok = |s: &str| check_against(&d, &obj(s)).is_ok();
    assert!(ok(r#"{"a":1,"b":null}"#));
    assert!(ok(r#"{"a":1,"b":"x","c":true}"#));
    assert!(ok(r#"{"a":1,"b":"x","c":null}"#));
    assert!(ok(r#"{"a":1}"#), "a missing field is not refused");
    assert!(!ok(r#"{"a":null,"b":"x"}"#), "required may not be null");
    assert!(!ok(r#"{"a":"1","b":"x"}"#), "wrong type");
}

#[test]
fn typescript_has_every_kind_and_version() {
    let ts = events_ts();
    for d in EVENTS {
        assert!(ts.contains(&format!("export type {} =", ts::body_name(d.kind))));
        assert!(ts.contains(&format!("  \"{}\": {},", d.kind, d.version)));
    }
    assert_eq!(
        ts::body_name("gate.attachment_blocked"),
        "GateAttachmentBlockedBody"
    );
}

#[test]
fn a_field_says_whether_it_must_be_there() {
    assert_eq!(f("a", Ty::Str).need, Need::Always);
    assert_eq!(null("b", Ty::Int).need, Need::Nullable);
    let o = opt("c", Ty::Bool);
    assert_eq!((o.name, o.ty, o.need), ("c", Ty::Bool, Need::Optional));
}
