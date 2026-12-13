//! Parse raw JSON into a validated [`UiSurface`] (M4 U-4).

use serde_json::Value;

use super::{
    ActionKind, DataOrigin, NodeKind, SourceRef, UiAction, UiNode, UiSurface, UiSurfaceError,
    validate,
};

fn parse_node_kind(s: &str) -> Result<NodeKind, UiSurfaceError> {
    match s {
        "stack" => Ok(NodeKind::Stack),
        "grid" => Ok(NodeKind::Grid),
        "card" => Ok(NodeKind::Card),
        "text" => Ok(NodeKind::Text),
        "stat" => Ok(NodeKind::Stat),
        "badge" => Ok(NodeKind::Badge),
        "table" => Ok(NodeKind::Table),
        "chart" => Ok(NodeKind::Chart),
        "choice" => Ok(NodeKind::Choice),
        "calculator" => Ok(NodeKind::Calculator),
        "checklist" => Ok(NodeKind::Checklist),
        "disclosure" => Ok(NodeKind::Disclosure),
        "tabs" => Ok(NodeKind::Tabs),
        "evidence" => Ok(NodeKind::Evidence),
        other => Err(UiSurfaceError::UnknownNodeType(other.to_owned())),
    }
}

fn parse_origin(s: &str) -> DataOrigin {
    match s {
        "observed" => DataOrigin::Observed,
        "user_provided" => DataOrigin::UserProvided,
        "derived" => DataOrigin::Derived,
        "hypothetical" => DataOrigin::Hypothetical,
        _ => DataOrigin::Unknown,
    }
}

fn parse_action_kind(s: &str) -> Result<ActionKind, UiSurfaceError> {
    match s {
        "local" => Ok(ActionKind::Local),
        "persist_state" => Ok(ActionKind::PersistState),
        "continue_agent" => Ok(ActionKind::ContinueAgent),
        "external_effect" => Ok(ActionKind::ExternalEffect),
        other => Err(UiSurfaceError::InvalidSpec(format!(
            "unknown action kind '{other}'"
        ))),
    }
}

fn req_str(v: &Value, key: &str) -> Result<String, UiSurfaceError> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| UiSurfaceError::InvalidSpec(format!("missing string '{key}'")))
}

fn parse_nodes(v: &Value) -> Result<Vec<UiNode>, UiSurfaceError> {
    let arr = v
        .get("nodes")
        .and_then(Value::as_array)
        .ok_or_else(|| UiSurfaceError::InvalidSpec("missing array 'nodes'".into()))?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let id = req_str(item, "id")?;
        let kind = parse_node_kind(&req_str(item, "type")?)?;
        let children = item
            .get("children")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|c| c.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let props = item
            .get("props")
            .cloned()
            .unwrap_or_else(|| Value::Object(Default::default()));
        out.push(UiNode {
            id,
            kind,
            children,
            props,
        });
    }
    Ok(out)
}

fn parse_sources(v: &Value) -> Vec<SourceRef> {
    v.get("source_refs")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|r| SourceRef {
                    event_seq: r.get("event_seq").and_then(Value::as_u64),
                    origin: parse_origin(r.get("origin").and_then(Value::as_str).unwrap_or("")),
                    label: r
                        .get("label")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_actions(v: &Value) -> Result<Vec<UiAction>, UiSurfaceError> {
    let Some(arr) = v.get("actions").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        out.push(UiAction {
            id: req_str(item, "id")?,
            kind: parse_action_kind(&req_str(item, "kind")?)?,
            label: req_str(item, "label")?,
        });
    }
    Ok(out)
}

/// Parse and strictly validate a JSON [`UiSurface`] specification (INV-ui-3).
pub fn from_json(v: &Value) -> Result<UiSurface, UiSurfaceError> {
    let schema_version = v
        .get("schema_version")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| UiSurfaceError::InvalidSpec("missing u32 'schema_version'".into()))?;
    let revision = v
        .get("revision")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(1);
    let surface = UiSurface {
        schema_version,
        surface_id: req_str(v, "surface_id")?,
        revision,
        title: v
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        fallback_text: v
            .get("fallback_text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        root: req_str(v, "root")?,
        nodes: parse_nodes(v)?,
        data: v
            .get("data")
            .cloned()
            .unwrap_or_else(|| Value::Object(Default::default())),
        source_refs: parse_sources(v),
        actions: parse_actions(v)?,
    };
    validate(&surface)?;
    Ok(surface)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn roundtrip_and_rejection_of_unknown_node_type() {
        let raw = json!({
            "schema_version": 1,
            "surface_id": "s1",
            "revision": 1,
            "title": "Demo",
            "fallback_text": "Demo text",
            "root": "r",
            "nodes": [{"id": "r", "type": "text", "props": {"text": "hi"}}],
            "actions": [{"id": "a1", "kind": "local", "label": "Go"}]
        });
        let parsed = from_json(&raw).unwrap();
        assert_eq!(parsed.surface_id, "s1");
        assert_eq!(parsed.actions.len(), 1);

        let bad = json!({
            "schema_version": 1,
            "surface_id": "s2",
            "root": "r",
            "nodes": [{"id": "r", "type": "script_tag"}]
        });
        assert!(matches!(
            from_json(&bad),
            Err(UiSurfaceError::UnknownNodeType(_))
        ));
    }
}
