//! Minimal A2UI-to-UiSurface bridge (M5 U-8).
//!
//! Maps a pinned subset of A2UI declarative components onto AnyBot's native
//! [`UiSurface`] (`schema_version = 1`) and validates the resulting surface
//! through [`crate::ui_surface::validate`]. Unsupported components (such as
//! raw HTML, scripts, or iframes) are deterministically rejected.

use serde_json::{Map, Value, json};

use crate::ui_surface::{
    ActionKind, NodeKind, UI_SCHEMA_VERSION, UiAction, UiNode, UiSurface, UiSurfaceError, validate,
};

/// Errors produced when bridging an A2UI payload into a native [`UiSurface`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum A2UiError {
    #[error("a2ui payload must be a JSON object")]
    NotObject,
    #[error("missing required field: {0}")]
    MissingField(&'static str),
    #[error("unsupported a2ui component: {0}")]
    UnsupportedComponent(String),
    #[error("a2ui action kind '{0}' is not permitted in the minimal catalog")]
    UnsupportedAction(String),
    #[error("surface validation failed: {0}")]
    InvalidSurface(#[from] UiSurfaceError),
}

fn map_component_kind(name: &str) -> Option<(NodeKind, Option<&'static str>)> {
    match name {
        "Column" => Some((NodeKind::Stack, Some("vertical"))),
        "Row" => Some((NodeKind::Stack, Some("horizontal"))),
        "Grid" => Some((NodeKind::Grid, None)),
        "Card" => Some((NodeKind::Card, None)),
        "Text" => Some((NodeKind::Text, None)),
        "Metric" | "Stat" => Some((NodeKind::Stat, None)),
        "Badge" | "Chip" => Some((NodeKind::Badge, None)),
        "Table" | "List" => Some((NodeKind::Table, None)),
        "Button" | "Choice" => Some((NodeKind::Choice, None)),
        "Tabs" => Some((NodeKind::Tabs, None)),
        "Checklist" => Some((NodeKind::Checklist, None)),
        _ => None,
    }
}

fn map_action_kind(raw: &str) -> Result<ActionKind, A2UiError> {
    match raw {
        "local" => Ok(ActionKind::Local),
        "persist_state" => Ok(ActionKind::PersistState),
        "continue_agent" => Ok(ActionKind::ContinueAgent),
        other => Err(A2UiError::UnsupportedAction(other.to_owned())),
    }
}

fn parse_node(raw: &Value) -> Result<UiNode, A2UiError> {
    let obj = raw.as_object().ok_or(A2UiError::NotObject)?;
    let id = obj
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or(A2UiError::MissingField("components[].id"))?
        .to_owned();
    let comp_name = obj
        .get("component")
        .and_then(Value::as_str)
        .ok_or(A2UiError::MissingField("components[].component"))?;
    let (kind, direction) = map_component_kind(comp_name)
        .ok_or_else(|| A2UiError::UnsupportedComponent(comp_name.to_owned()))?;
    let children = obj
        .get("children")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let mut props = obj
        .get("props")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_else(Map::new);
    if let Some(dir) = direction {
        props
            .entry("direction".to_owned())
            .or_insert_with(|| json!(dir));
    }
    Ok(UiNode {
        id,
        kind,
        children,
        props: Value::Object(props),
    })
}

/// Bridge an A2UI surface JSON object into a validated native [`UiSurface`].
pub fn bridge_surface(raw: &Value) -> Result<UiSurface, A2UiError> {
    let obj = raw.as_object().ok_or(A2UiError::NotObject)?;
    let surface_id = obj
        .get("surfaceId")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or(A2UiError::MissingField("surfaceId"))?
        .to_owned();
    let title = obj
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("A2UI Surface")
        .to_owned();
    let fallback_text = obj
        .get("fallbackText")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or(A2UiError::MissingField("fallbackText"))?
        .to_owned();
    let root = obj
        .get("root")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or(A2UiError::MissingField("root"))?
        .to_owned();
    let raw_components = obj
        .get("components")
        .and_then(Value::as_array)
        .ok_or(A2UiError::MissingField("components"))?;
    let mut nodes = Vec::with_capacity(raw_components.len());
    for item in raw_components {
        nodes.push(parse_node(item)?);
    }
    let mut actions = Vec::new();
    if let Some(raw_actions) = obj.get("actions").and_then(Value::as_array) {
        for a in raw_actions {
            let a_obj = a.as_object().ok_or(A2UiError::NotObject)?;
            let id = a_obj
                .get("id")
                .and_then(Value::as_str)
                .ok_or(A2UiError::MissingField("actions[].id"))?
                .to_owned();
            let kind_str = a_obj.get("kind").and_then(Value::as_str).unwrap_or("local");
            let kind = map_action_kind(kind_str)?;
            let label = a_obj
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or(&id)
                .to_owned();
            actions.push(UiAction { id, kind, label });
        }
    }
    let data = obj.get("data").cloned().unwrap_or_else(|| json!({}));
    let surface = UiSurface {
        schema_version: UI_SCHEMA_VERSION,
        surface_id,
        revision: 1,
        title,
        fallback_text,
        root,
        nodes,
        data,
        source_refs: Vec::new(),
        actions,
    };
    validate(&surface)?;
    Ok(surface)
}

#[cfg(test)]
mod tests {
    use super::*;

    // INV-a2ui-1
    #[test]
    fn bridges_minimal_catalog_and_rejects_unsupported_components_or_external_effect() {
        let valid = json!({
            "surfaceId": "a2ui-1",
            "title": "Plan Summary",
            "fallbackText": "Plan A vs Plan B",
            "root": "root",
            "components": [
                {"id": "root", "component": "Column", "children": ["m1", "b1"]},
                {"id": "m1", "component": "Metric", "props": {"label": "Cost", "value": "$12"}},
                {"id": "b1", "component": "Button", "props": {"action_id": "pick", "label": "Choose"}}
            ],
            "actions": [
                {"id": "pick", "kind": "persist_state", "label": "Choose"}
            ]
        });
        let surface = bridge_surface(&valid).expect("valid minimal A2UI surface");
        assert_eq!(surface.schema_version, UI_SCHEMA_VERSION);
        assert_eq!(surface.nodes.len(), 3);
        assert_eq!(surface.nodes[0].kind, NodeKind::Stack);
        assert_eq!(surface.nodes[0].props["direction"], "vertical");
        assert_eq!(surface.nodes[1].kind, NodeKind::Stat);
        assert_eq!(surface.nodes[2].kind, NodeKind::Choice);

        // Unsupported component (Script / Iframe / Html) must be rejected.
        for bad in ["Script", "Iframe", "Html", "CustomWidget"] {
            let payload = json!({
                "surfaceId": "a2ui-bad",
                "fallbackText": "fallback",
                "root": "r",
                "components": [{"id": "r", "component": bad}]
            });
            assert_eq!(
                bridge_surface(&payload),
                Err(A2UiError::UnsupportedComponent(bad.to_owned()))
            );
        }

        // ExternalEffect action cannot be declared via A2UI bridge.
        let ext = json!({
            "surfaceId": "a2ui-ext",
            "fallbackText": "fallback",
            "root": "r",
            "components": [{"id": "r", "component": "Text", "props": {"text": "hi"}}],
            "actions": [{"id": "run", "kind": "external_effect", "label": "Run"}]
        });
        assert_eq!(
            bridge_surface(&ext),
            Err(A2UiError::UnsupportedAction("external_effect".to_owned()))
        );
    }
}
