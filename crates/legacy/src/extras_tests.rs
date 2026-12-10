//! Unit tests for `extras`.
use super::*;
use crate::test_support::{Shape, write_old_folder};

fn state_of(dir: &Path) -> State {
    let mut v: Value =
        serde_json::from_slice(&std::fs::read(dir.join("state.json")).unwrap()).unwrap();
    let key = crate::seal::key_from_hex(crate::test_support::KEY_HEX);
    crate::seal::open_all(&mut v, key.as_ref());
    serde_json::from_value(v).unwrap()
}

#[test]
fn only_the_persons_skills_come_with_their_files() {
    let dir = anybot_store::scratch::dir("legacy-extras", "skills");
    write_old_folder(&dir, &Shape::default());
    let s = skills(&dir, &state_of(&dir));
    let names: Vec<&str> = s.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(names, ["notes-helper", "trip-planner", "daily-brief"]);
    assert_eq!(s[0].files[0].0, "SKILL.md");
    assert!(s[0].files.iter().any(|(p, _)| p == "scripts/run.sh"));
    let md = String::from_utf8(s[1].files[0].1.clone()).unwrap();
    assert!(md.contains("name: trip-planner") && md.contains("Plan it."));
}

#[test]
fn connector_secrets_are_taken_out_of_the_settings() {
    let dir = anybot_store::scratch::dir("legacy-extras", "mcp");
    write_old_folder(&dir, &Shape::default());
    let m = mcp(&state_of(&dir));
    assert_eq!(m.len(), 4);
    assert_eq!(m[0].secrets[0].0, "env.API_KEY");
    assert_eq!(m[0].secrets[0].1.expose(), "mcp-secret-1");
    assert_eq!(
        m[0].config["env"]["API_KEY"],
        json!({ "secret": "env.API_KEY" })
    );
}

// FR-mig-10: pages keep their ms times and history
#[test]
fn pages_keep_times_and_history() {
    let dir = anybot_store::scratch::dir("legacy-extras", "pages");
    write_old_folder(&dir, &Shape::default());
    let p = pages(&state_of(&dir));
    assert_eq!(p.len(), 5);
    assert_eq!(p[4].created_ms, crate::test_support::T0 + 10);
    assert_eq!(p[4].history[0].2, "first draft");
}

#[test]
fn other_kinds_are_exported_without_secrets() {
    let st: State = serde_json::from_value(json!({
        "bots": [{ "id": 1, "routines": [{ "id": 3, "title": "morning", "next_run": 1_700_000_000 }] }],
        "channels": [{ "id": 1, "kind": "telegram", "token": "tg-secret" }]
    }))
    .unwrap();
    let o = other(&st);
    assert_eq!(
        o.iter()
            .map(|x| (x.kind.as_str(), x.count))
            .collect::<Vec<_>>(),
        [("routines", 1), ("channels", 1)]
    );
    assert!(!o[1].data.to_string().contains("tg-secret"));
}

#[test]
fn slugs_match_the_old_folders() {
    assert_eq!(slug_of("Notes Helper!"), "notes-helper");
    assert_eq!(slug_of("  "), "skill");
}
