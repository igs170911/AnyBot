//! Face validation: old faces, layered faces, and everything that must be refused.

use serde_json::{Value, json};

use super::*;

fn base(extra: &Value) -> Value {
    let mut v = json!({"shape": "cat", "accessory": null, "color": "#7fc8ff"});
    if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    v
}

fn bad(extra: &Value) -> FaceError {
    Face::from_json(&base(extra)).unwrap_err()
}

#[test]
fn face_from_name_is_stable() {
    assert_eq!(face_from_name("小幫手"), face_from_name("  小幫手 "));
    assert_eq!(face_from_name("Ann"), face_from_name("ann"));
    let faces: std::collections::HashSet<_> = (0..20)
        .map(|i| face_from_name(&format!("bot{i}")).to_json().to_string())
        .collect();
    assert!(faces.len() > 5);
    assert_eq!(face_from_name("x").validate(), Ok(()));
}

#[test]
fn old_faces_stay_valid_and_unchanged() {
    let ok = json!({"shape": "cat", "accessory": "crown", "color": "#AABBCC"});
    let f = Face::from_json(&ok).unwrap();
    assert_eq!(f.color, "#aabbcc");
    assert_eq!(
        f.to_json(),
        json!({"shape": "cat", "accessory": "crown", "color": "#aabbcc"})
    );
    let none = json!({"shape": "cat", "accessory": "none", "color": "#aabbcc"});
    assert_eq!(Face::from_json(&none).map(|f| f.accessory), Ok(None));
    let e = |v: Value| Face::from_json(&v).unwrap_err();
    assert_eq!(
        e(json!({"shape": "cube", "color": "#aabbcc"})),
        FaceError::Shape
    );
    assert_eq!(
        e(json!({"shape": "cat", "accessory": "jetpack", "color": "#aabbcc"})),
        FaceError::Accessory
    );
    assert_eq!(e(json!({"shape": "cat", "color": "red"})), FaceError::Color);
    assert_eq!(e(json!({"shape": "cat"})), FaceError::Format);
    assert_eq!(e(json!("cat")), FaceError::Format);
    for c in COLORS {
        assert!(is_hex_color(c));
    }
}

#[test]
fn layered_face_round_trips() {
    let v = base(&json!({
        "alpha": 55,
        "pattern": {"kind": "camo", "color": "#3D4A2A"},
        "eyes": "star", "mouth": "grin", "blush": "#ff9fb2",
        "expr": {"think": {"eyes": "spiral"}, "done": {"mouth": "open"}},
        "worn": {
            "head": {"item": "capback", "c1": "#1d1a17", "a": 80},
            "hand": {"item": "skate", "c1": "#ff2fb9", "c2": "#00e5ff", "hide": true},
            "back": {"item": "wings"}
        }
    }));
    let f = Face::from_json(&v).unwrap();
    let out = f.to_json();
    assert_eq!(out["pattern"]["color"], "#3d4a2a");
    assert_eq!(Face::from_json(&out).unwrap(), f);
    assert_eq!(out["worn"]["hand"]["hide"], true);
}

#[test]
fn bad_layers_are_refused() {
    assert_eq!(bad(&json!({"alpha": 2})), FaceError::Layer("alpha"));
    assert_eq!(bad(&json!({"alpha": 101})), FaceError::Layer("alpha"));
    assert_eq!(
        bad(&json!({"pattern": {"kind": "plaid"}})),
        FaceError::Layer("pattern")
    );
    assert_eq!(
        bad(&json!({"pattern": {"kind": "camo", "color": "x"}})),
        FaceError::Color
    );
    assert_eq!(bad(&json!({"eyes": "laser"})), FaceError::Layer("eyes"));
    assert_eq!(bad(&json!({"mouth": 3})), FaceError::Layer("mouth"));
    assert_eq!(bad(&json!({"blush": "pink"})), FaceError::Color);
    assert_eq!(
        bad(&json!({"expr": {"angry": {}}})),
        FaceError::Layer("state")
    );
    assert_eq!(
        bad(&json!({"expr": {"idle": {"eyes": "no"}}})),
        FaceError::Layer("eyes")
    );
    assert_eq!(
        bad(&json!({"worn": {"feet": {"item": "skate"}}})),
        FaceError::Layer("slot")
    );
    // An item must fit its slot.
    assert_eq!(
        bad(&json!({"worn": {"head": {"item": "skate"}}})),
        FaceError::Layer("item")
    );
    assert_eq!(
        bad(&json!({"worn": {"head": {}}})),
        FaceError::Layer("item")
    );
    assert_eq!(
        bad(&json!({"worn": {"head": {"item": "cap", "x": 1}}})),
        FaceError::Layer("item")
    );
    assert_eq!(
        bad(&json!({"worn": {"head": {"item": "cap", "c1": "#12"}}})),
        FaceError::Color
    );
    assert_eq!(
        bad(&json!({"worn": {"head": {"item": "cap", "a": 0}}})),
        FaceError::Layer("alpha")
    );
    assert_eq!(bad(&json!({"sparkle": true})), FaceError::Format);
}

#[test]
fn every_legacy_accessory_has_a_slot() {
    for a in ACCESSORIES {
        assert!(SLOTS.iter().any(|(_, items)| items.contains(a)), "{a}");
    }
}
