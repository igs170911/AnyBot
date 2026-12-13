//! Native declarative UI surface schema and strict validator (M4 U-4).
//!
//! No model-generated JavaScript, HTML event handlers, or arbitrary expressions
//! are permitted; every surface is validated before persistence or rendering.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

/// Current native UI surface schema version.
pub const UI_SCHEMA_VERSION: u32 = 1;
/// Maximum serialized inline JSON payload size (64 KiB).
pub const MAX_SURFACE_BYTES: usize = 64 * 1024;
/// Maximum number of nodes in one surface.
pub const MAX_SURFACE_NODES: usize = 128;
/// Maximum tree depth from root.
pub const MAX_SURFACE_DEPTH: usize = 12;
/// Maximum inline rows for a table data array.
pub const MAX_TABLE_ROWS: usize = 200;
/// Maximum inline data points for a chart data array.
pub const MAX_CHART_POINTS: usize = 1_000;

/// Whitelisted native component types (M4 U-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Stack,
    Grid,
    Card,
    Text,
    Stat,
    Badge,
    Table,
    Chart,
    Choice,
    Calculator,
    Checklist,
    Disclosure,
    Tabs,
    Evidence,
}

impl NodeKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stack => "stack",
            Self::Grid => "grid",
            Self::Card => "card",
            Self::Text => "text",
            Self::Stat => "stat",
            Self::Badge => "badge",
            Self::Table => "table",
            Self::Chart => "chart",
            Self::Choice => "choice",
            Self::Calculator => "calculator",
            Self::Checklist => "checklist",
            Self::Disclosure => "disclosure",
            Self::Tabs => "tabs",
            Self::Evidence => "evidence",
        }
    }
}

/// Provenance of data displayed in a UI surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataOrigin {
    Observed,
    UserProvided,
    Derived,
    Hypothetical,
    Unknown,
}

impl DataOrigin {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Observed => "observed",
            Self::UserProvided => "user_provided",
            Self::Derived => "derived",
            Self::Hypothetical => "hypothetical",
            Self::Unknown => "unknown",
        }
    }
}

/// Reference tying displayed data back to a verifiable source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRef {
    pub event_seq: Option<u64>,
    pub origin: DataOrigin,
    pub label: String,
}

/// Four-tier interaction model (M4 U-6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Local,
    PersistState,
    ContinueAgent,
    ExternalEffect,
}

impl ActionKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::PersistState => "persist_state",
            Self::ContinueAgent => "continue_agent",
            Self::ExternalEffect => "external_effect",
        }
    }
}

/// Declared interactive action on a surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiAction {
    pub id: String,
    pub kind: ActionKind,
    pub label: String,
}

/// One declarative component node in a surface tree.
#[derive(Debug, Clone, PartialEq)]
pub struct UiNode {
    pub id: String,
    pub kind: NodeKind,
    pub children: Vec<String>,
    pub props: Value,
}

/// Validated native UI surface specification.
#[derive(Debug, Clone, PartialEq)]
pub struct UiSurface {
    pub schema_version: u32,
    pub surface_id: String,
    pub revision: u32,
    pub title: String,
    pub fallback_text: String,
    pub root: String,
    pub nodes: Vec<UiNode>,
    pub data: Value,
    pub source_refs: Vec<SourceRef>,
    pub actions: Vec<UiAction>,
}

impl UiSurface {
    /// Serialize to a JSON value matching the wire schema.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let nodes: Vec<Value> = self
            .nodes
            .iter()
            .map(|n| {
                json!({
                    "id": n.id,
                    "type": n.kind.as_str(),
                    "children": n.children,
                    "props": n.props,
                })
            })
            .collect();
        let source_refs: Vec<Value> = self
            .source_refs
            .iter()
            .map(|r| {
                json!({
                    "event_seq": r.event_seq,
                    "origin": r.origin.as_str(),
                    "label": r.label,
                })
            })
            .collect();
        let actions: Vec<Value> = self
            .actions
            .iter()
            .map(|a| {
                json!({
                    "id": a.id,
                    "kind": a.kind.as_str(),
                    "label": a.label,
                })
            })
            .collect();
        json!({
            "schema_version": self.schema_version,
            "surface_id": self.surface_id,
            "revision": self.revision,
            "title": self.title,
            "fallback_text": self.fallback_text,
            "root": self.root,
            "nodes": nodes,
            "data": self.data,
            "source_refs": source_refs,
            "actions": actions,
        })
    }
}

/// Why a [`UiSurface`] failed validation.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UiSurfaceError {
    #[error("unsupported schema_version {0}")]
    UnsupportedVersion(u32),
    #[error("surface payload exceeds {MAX_SURFACE_BYTES} bytes")]
    PayloadTooLarge,
    #[error("too many nodes ({0} > {MAX_SURFACE_NODES})")]
    TooManyNodes(usize),
    #[error("missing root node '{0}'")]
    MissingRoot(String),
    #[error("duplicate node id '{0}'")]
    DuplicateNodeId(String),
    #[error("unknown child node '{0}'")]
    UnknownChild(String),
    #[error("cycle detected at node '{0}'")]
    Cycle(String),
    #[error("tree depth exceeds {MAX_SURFACE_DEPTH}")]
    TooDeep,
    #[error("orphan node '{0}' not reachable from root")]
    OrphanNode(String),
    #[error("forbidden object key '{0}'")]
    ForbiddenKey(String),
    #[error("dangerous URL value")]
    DangerousUrl,
    #[error("table data exceeds {MAX_TABLE_ROWS} rows")]
    TooManyTableRows,
    #[error("chart data exceeds {MAX_CHART_POINTS} points")]
    TooManyChartPoints,
    #[error("unknown node type '{0}'")]
    UnknownNodeType(String),
    #[error("invalid surface specification: {0}")]
    InvalidSpec(String),
}

/// Validate a [`UiSurface`] against all structural, size, and safety invariants (INV-ui-3).
pub fn validate(surface: &UiSurface) -> Result<(), UiSurfaceError> {
    if surface.schema_version != UI_SCHEMA_VERSION {
        return Err(UiSurfaceError::UnsupportedVersion(surface.schema_version));
    }
    if surface.nodes.len() > MAX_SURFACE_NODES {
        return Err(UiSurfaceError::TooManyNodes(surface.nodes.len()));
    }
    let bytes =
        serde_json::to_vec(&surface.to_json()).map_err(|_| UiSurfaceError::PayloadTooLarge)?;
    if bytes.len() > MAX_SURFACE_BYTES {
        return Err(UiSurfaceError::PayloadTooLarge);
    }
    let by_id = index_nodes(&surface.nodes)?;
    if surface.root.is_empty() || !by_id.contains_key(surface.root.as_str()) {
        return Err(UiSurfaceError::MissingRoot(surface.root.clone()));
    }
    let mut visited = BTreeSet::new();
    let mut stack = BTreeSet::new();
    walk(&surface.root, &by_id, 1, &mut visited, &mut stack)?;
    for node in &surface.nodes {
        if !visited.contains(node.id.as_str()) {
            return Err(UiSurfaceError::OrphanNode(node.id.clone()));
        }
        check_value(&node.props)?;
        check_data_limits(node, &surface.data)?;
    }
    check_value(&surface.data)?;
    Ok(())
}

fn index_nodes(nodes: &[UiNode]) -> Result<BTreeMap<&str, &UiNode>, UiSurfaceError> {
    let mut map = BTreeMap::new();
    for node in nodes {
        if map.insert(node.id.as_str(), node).is_some() {
            return Err(UiSurfaceError::DuplicateNodeId(node.id.clone()));
        }
    }
    Ok(map)
}

fn walk<'a>(
    id: &'a str,
    by_id: &BTreeMap<&'a str, &'a UiNode>,
    depth: usize,
    visited: &mut BTreeSet<&'a str>,
    stack: &mut BTreeSet<&'a str>,
) -> Result<(), UiSurfaceError> {
    if depth > MAX_SURFACE_DEPTH {
        return Err(UiSurfaceError::TooDeep);
    }
    if !stack.insert(id) {
        return Err(UiSurfaceError::Cycle(id.to_owned()));
    }
    visited.insert(id);
    if let Some(node) = by_id.get(id) {
        for child in &node.children {
            if !by_id.contains_key(child.as_str()) {
                return Err(UiSurfaceError::UnknownChild(child.clone()));
            }
            walk(child, by_id, depth + 1, visited, stack)?;
        }
    }
    stack.remove(id);
    Ok(())
}

fn check_value(v: &Value) -> Result<(), UiSurfaceError> {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                if matches!(k.as_str(), "__proto__" | "constructor" | "prototype") {
                    return Err(UiSurfaceError::ForbiddenKey(k.clone()));
                }
                check_value(val)?;
            }
        }
        Value::Array(items) => {
            for item in items {
                check_value(item)?;
            }
        }
        Value::String(s) => {
            let low = s.trim().to_ascii_lowercase();
            if low.starts_with("javascript:")
                || low.starts_with("vbscript:")
                || low.starts_with("data:text/html")
            {
                return Err(UiSurfaceError::DangerousUrl);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
    Ok(())
}

fn check_data_limits(node: &UiNode, data: &Value) -> Result<(), UiSurfaceError> {
    let Some(ptr) = node.props.get("data_ref").and_then(Value::as_str) else {
        return Ok(());
    };
    let Some(arr) = data.pointer(ptr).and_then(Value::as_array) else {
        return Ok(());
    };
    match node.kind {
        NodeKind::Table if arr.len() > MAX_TABLE_ROWS => Err(UiSurfaceError::TooManyTableRows),
        NodeKind::Chart if arr.len() > MAX_CHART_POINTS => Err(UiSurfaceError::TooManyChartPoints),
        _ => Ok(()),
    }
}

mod parse;
pub use parse::from_json;

#[cfg(test)]
mod props_tests;
