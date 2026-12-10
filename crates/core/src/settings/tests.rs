//! Tests of the settings registry.

use super::*;
use serde_json::json;

#[test]
fn every_setting_has_default_and_label() {
    let mut seen = std::collections::HashSet::new();
    for d in SETTINGS {
        assert!(seen.insert(d.key), "duplicate key {}", d.key);
        for lang in [Lang::ZhTw, Lang::En] {
            assert!(
                !d.label(lang).is_empty() && !d.help(lang).is_empty(),
                "{}",
                d.key
            );
        }
        assert_eq!(validate(d.key, &d.default_value()), Ok(()), "{}", d.key);
    }
}

// FR-bot-21
/// NFR-bot-2: made from the registry, so a new setting is covered the day it is added.
#[test]
fn every_setting_refuses_its_refused_values_and_takes_its_default() {
    for d in SETTINGS {
        assert_eq!(d.check(&d.default_value()), Ok(()), "{}", d.key);
        for bad in d.refused_values() {
            assert!(d.check(&bad).is_err(), "{} took {bad}", d.key);
            assert!(validate(d.key, &bad).is_err(), "{} took {bad}", d.key);
        }
        if let SettingKind::Int { min, max, .. } = d.kind {
            assert_eq!(d.check(&json!(min)), Ok(()), "{}", d.key);
            assert_eq!(d.check(&json!(max)), Ok(()), "{}", d.key);
        }
    }
}

#[test]
fn permission_mode_is_validated() {
    for ok in ["ask_all", "rules", "allow_all"] {
        assert_eq!(validate("bot.permission_mode", &json!(ok)), Ok(()));
    }
    assert!(validate("bot.permission_mode", &json!("yolo")).is_err());
    assert!(validate("bot.permission_mode", &json!(1)).is_err());
    assert!(validate("bot.max_steps", &json!(0)).is_err());
    assert_eq!(validate("bot.max_steps", &json!(100_000)), Ok(()));
    assert!(validate("bot.tools.files", &json!("yes")).is_err());
}

#[test]
fn messages_are_readable() {
    assert_eq!(
        validate("server.port", &json!(80)).unwrap_err().to_string(),
        "超出範圍：1024～65535"
    );
    assert!(validate("server.port", &json!("80")).is_err());
    assert!(validate("nope", &json!(1)).is_err());
}

#[test]
fn the_areas_are_joined_in_order_into_the_whole_list() {
    let joined = joined();
    assert_eq!(joined.len(), COUNT);
    assert_eq!(joined[0].key, AREAS[0][0].key);
    let last = AREAS[AREAS.len() - 1];
    assert_eq!(joined[COUNT - 1].key, last[last.len() - 1].key);
    assert!(joined.iter().zip(ALL.iter()).all(|(a, b)| a.key == b.key));
}

#[test]
fn a_wrong_bool_has_its_own_message_code() {
    assert_eq!(
        SettingError::WrongType("bool").parts().0,
        "setting_wrong_bool"
    );
}

/// Every non-test web source file, as (path, text).
fn web_sources(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        let name = p.to_string_lossy().into_owned();
        if p.is_dir() {
            web_sources(&p, out);
        } else if (name.ends_with(".ts") || name.ends_with(".tsx"))
            && !name.contains(".test.")
            && !name.contains("testutil")
        {
            out.push((name, std::fs::read_to_string(&p).unwrap()));
        }
    }
}

// NFR-set-3
/// Every setting is either drawn on a page of the web (its key is written
/// there) or marked internal; an internal one is not drawn on a manage page
/// or in the shared Bot settings.
#[test]
fn every_setting_is_drawn_on_a_page_or_marked_internal() {
    let web = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/src");
    let mut files = Vec::new();
    web_sources(&web, &mut files);
    assert!(files.len() > 50, "web sources not found under {web:?}");
    let named = |key: &str, f: &(String, String)| {
        ["\"", "'", "`"]
            .iter()
            .any(|q| f.1.contains(&format!("{q}{key}{q}")))
    };
    let drawing = |path: &str| path.contains("/features/manage/") || path.contains("/ui/");
    for d in SETTINGS {
        let at: Vec<&(String, String)> = files.iter().filter(|f| named(d.key, f)).collect();
        if d.internal {
            let drawn: Vec<&String> = at.iter().map(|f| &f.0).filter(|p| drawing(p)).collect();
            assert!(
                drawn.is_empty(),
                "{} is internal but drawn in {drawn:?}",
                d.key
            );
        } else {
            assert!(!at.is_empty(), "{} is not drawn on any page", d.key);
        }
    }
}

/// The settings wiki 103 cut (12-04) are gone from the list; their values
/// are internal now.
#[test]
fn the_cut_settings_are_not_in_the_list() {
    for key in CUT_SETTINGS {
        assert!(find(key).is_none(), "{key}");
    }
    assert_eq!(SETTINGS.len(), 42);
}

// FR-mem-10
#[test]
fn the_embedding_source_is_one_of_three_and_the_model_name_is_plain() {
    for ok in ["builtin", "ollama", "openai"] {
        assert_eq!(validate("memory.embed.source", &json!(ok)), Ok(()));
    }
    assert!(validate("memory.embed.source", &json!("cloud")).is_err());
    assert_eq!(validate("memory.embed.model", &json!("bge-m3")), Ok(()));
    assert!(validate("memory.embed.model", &json!("a\nb")).is_err());
    assert!(validate("memory.embed.model", &json!("x".repeat(201))).is_err());
    assert!(validate("memory.embed.provider", &json!(-1)).is_err());
    // the key is never a setting: only the provider's id is
    assert!(
        SETTINGS
            .iter()
            .all(|d| !d.key.starts_with("memory.embed.") || !d.key.contains("key"))
    );
}
