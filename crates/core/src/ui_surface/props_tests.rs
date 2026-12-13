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
