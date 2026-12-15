//! Property and unit tests for [`crate::ui_surface`] (INV-ui-3).

use proptest::prelude::*;
use serde_json::json;

use super::{
    ActionKind, DataOrigin, MAX_SURFACE_NODES, MAX_TABLE_ROWS, NodeKind, SourceRef,
    UI_SCHEMA_VERSION, UiAction, UiNode, UiSurface, UiSurfaceError, validate,
};

fn minimal_valid() -> UiSurface {
    UiSurface {
        schema_version: UI_SCHEMA_VERSION,
        surface_id: "ui_01".into(),
        revision: 1,
        title: "Comparison".into(),
        fallback_text: "A: 120 ms; B: 180 ms".into(),
        root: "root".into(),
        nodes: vec![
            UiNode {
                id: "root".into(),
                kind: NodeKind::Stack,
                children: vec!["tbl".into()],
                props: json!({}),
            },
            UiNode {
                id: "tbl".into(),
                kind: NodeKind::Table,
                children: vec![],
                props: json!({ "data_ref": "/rows" }),
            },
        ],
        data: json!({ "rows": [{"name": "A", "ms": 120}, {"name": "B", "ms": 180}] }),
        source_refs: vec![SourceRef {
            event_seq: Some(42),
            origin: DataOrigin::Observed,
            label: "benchmark".into(),
        }],
        actions: vec![UiAction {
            id: "sort".into(),
            kind: ActionKind::Local,
            label: "Sort".into(),
        }],
    }
}

// INV-ui-3
#[test]
fn valid_surface_passes_and_structural_violations_are_rejected() {
    assert_eq!(validate(&minimal_valid()), Ok(()));

    let mut bad_ver = minimal_valid();
    bad_ver.schema_version = 99;
    assert_eq!(
        validate(&bad_ver),
        Err(UiSurfaceError::UnsupportedVersion(99))
    );

    let mut cycle = minimal_valid();
    cycle.nodes[1].children.push("root".into());
    assert!(matches!(validate(&cycle), Err(UiSurfaceError::Cycle(_))));

    let mut orphan = minimal_valid();
    orphan.nodes.push(UiNode {
        id: "stray".into(),
        kind: NodeKind::Text,
        children: vec![],
        props: json!({}),
    });
    assert_eq!(
        validate(&orphan),
        Err(UiSurfaceError::OrphanNode("stray".into()))
    );

    let mut too_many_rows = minimal_valid();
    too_many_rows.data = json!({ "rows": vec![json!({"x": 1}); MAX_TABLE_ROWS + 1] });
    assert_eq!(
        validate(&too_many_rows),
        Err(UiSurfaceError::TooManyTableRows)
    );
}

proptest! {
    #[test]
    fn forbidden_keys_and_dangerous_urls_are_always_rejected(
        key in prop_oneof![Just("__proto__"), Just("constructor"), Just("prototype")],
        scheme in prop_oneof![Just("javascript:alert(1)"), Just("  JAVASCRIPT:void(0)"), Just("data:text/html,<script>")],
    ) {
        let mut s1 = minimal_valid();
        s1.data = json!({ key: "x" });
        prop_assert_eq!(validate(&s1), Err(UiSurfaceError::ForbiddenKey(key.to_owned())));

        let mut s2 = minimal_valid();
        s2.nodes[0].props = json!({ "href": scheme });
        prop_assert_eq!(validate(&s2), Err(UiSurfaceError::DangerousUrl));
    }

    #[test]
    fn exceeding_node_limit_is_always_rejected(extra in 1usize..20) {
        let mut s = minimal_valid();
        let total = MAX_SURFACE_NODES + extra;
        s.nodes = (0..total)
            .map(|i| UiNode {
                id: format!("n{i}"),
                kind: NodeKind::Text,
                children: vec![],
                props: json!({}),
            })
            .collect();
        s.root = "n0".into();
        prop_assert_eq!(validate(&s), Err(UiSurfaceError::TooManyNodes(total)));
    }
}

// INV-ui-3
#[test]
fn remaining_structural_violations_are_rejected_with_their_own_error() {
    let mut big = minimal_valid();
    big.fallback_text = "x".repeat(super::MAX_SURFACE_BYTES);
    assert_eq!(validate(&big), Err(UiSurfaceError::PayloadTooLarge));

    let mut missing = minimal_valid();
    missing.root = "nope".into();
    assert_eq!(
        validate(&missing),
        Err(UiSurfaceError::MissingRoot("nope".into()))
    );
    let mut empty_root = minimal_valid();
    empty_root.root = String::new();
    assert_eq!(
        validate(&empty_root),
        Err(UiSurfaceError::MissingRoot(String::new()))
    );

    let mut dup = minimal_valid();
    dup.nodes.push(dup.nodes[0].clone());
    assert_eq!(
        validate(&dup),
        Err(UiSurfaceError::DuplicateNodeId("root".into()))
    );

    let mut unknown = minimal_valid();
    unknown.nodes[0].children.push("ghost".into());
    assert_eq!(
        validate(&unknown),
        Err(UiSurfaceError::UnknownChild("ghost".into()))
    );

    let mut chart = minimal_valid();
    chart.nodes[1].kind = NodeKind::Chart;
    chart.data = json!({ "rows": vec![json!(1); super::MAX_CHART_POINTS + 1] });
    assert_eq!(validate(&chart), Err(UiSurfaceError::TooManyChartPoints));

    let mut deep = minimal_valid();
    deep.nodes.clear();
    let depth = super::MAX_SURFACE_DEPTH + 1;
    for i in 0..depth {
        deep.nodes.push(UiNode {
            id: format!("n{i}"),
            kind: NodeKind::Stack,
            children: if i + 1 < depth {
                vec![format!("n{}", i + 1)]
            } else {
                vec![]
            },
            props: json!({}),
        });
    }
    deep.root = "n0".into();
    assert_eq!(validate(&deep), Err(UiSurfaceError::TooDeep));
}

#[test]
fn wire_names_are_stable_and_the_json_roundtrips_through_the_parser() {
    use std::collections::HashSet;
    let kinds = [
        NodeKind::Stack,
        NodeKind::Grid,
        NodeKind::Card,
        NodeKind::Text,
        NodeKind::Stat,
        NodeKind::Badge,
        NodeKind::Table,
        NodeKind::Chart,
        NodeKind::Choice,
        NodeKind::Calculator,
        NodeKind::Checklist,
        NodeKind::Disclosure,
        NodeKind::Tabs,
        NodeKind::Evidence,
    ];
    let names: HashSet<&str> = kinds.iter().map(|k| k.as_str()).collect();
    assert_eq!(names.len(), kinds.len());
    let origins = [
        (DataOrigin::Observed, "observed"),
        (DataOrigin::UserProvided, "user_provided"),
        (DataOrigin::Derived, "derived"),
        (DataOrigin::Hypothetical, "hypothetical"),
        (DataOrigin::Unknown, "unknown"),
    ];
    for (o, n) in origins {
        assert_eq!(o.as_str(), n);
    }
    let actions = [
        (ActionKind::Local, "local"),
        (ActionKind::PersistState, "persist_state"),
        (ActionKind::ContinueAgent, "continue_agent"),
        (ActionKind::ExternalEffect, "external_effect"),
    ];
    for (a, n) in actions {
        assert_eq!(a.as_str(), n);
    }

    // every kind, origin and action kind survives to_json -> from_json
    for (i, kind) in kinds.iter().enumerate() {
        let mut s = minimal_valid();
        s.nodes[1].kind = *kind;
        s.nodes[1].props = json!({});
        s.source_refs[0].origin = origins[i % origins.len()].0;
        s.actions[0].kind = actions[i % actions.len()].0;
        let back = super::from_json(&s.to_json()).unwrap();
        assert_eq!(back, s);
    }
}
