//! What the agent asks and does by itself, read for AnyBot's loop: a
//! `session/request_permission` becomes a [`PermissionAsk`] (tool name and
//! arguments the rules know), the answer picks one of the agent's options,
//! and tool calls the agent makes without asking are noticed so they count
//! as steps (FR-loop-19).

use std::collections::HashMap;

use serde_json::{Value, json};

use super::host::{FileEdit, PermissionAsk};

/// What is known of one tool call of the agent, from its updates.
#[derive(Debug, Default, Clone)]
pub(super) struct Known {
    title: String,
    kind: String,
    /// The agent's real tool name (`_meta.claudeCode.toolName`, else `name`).
    tool_name: String,
    raw: Value,
    path: String,
    /// The `diff` content of the call: path, whether the file is new, the texts.
    diff: Option<FileEdit>,
    /// The loop has been told about it (as a question or as an action).
    pub counted: bool,
}

/// The agent's tool calls of this session, by its id for them.
pub(super) type Calls = HashMap<String, Known>;

fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

/// Take what `fields` (a `tool_call`, `tool_call_update` or the `toolCall`
/// of a permission request) says into the record of its call.
fn merge(known: &mut Known, fields: &Value) {
    if let Some(t) = text(fields, "title") {
        t.clone_into(&mut known.title);
    }
    if let Some(k) = text(fields, "kind") {
        k.clone_into(&mut known.kind);
    }
    let named = fields
        .pointer("/_meta/claudeCode/toolName")
        .and_then(Value::as_str)
        .filter(|n| !n.is_empty())
        .or_else(|| text(fields, "name"));
    if let Some(n) = named {
        n.clone_into(&mut known.tool_name);
    }
    if let Some(raw) = fields.get("rawInput").filter(|r| !r.is_null()) {
        known.raw = raw.clone();
    }
    let located = fields
        .pointer("/locations/0/path")
        .and_then(Value::as_str)
        .filter(|p| !p.is_empty());
    if let Some(p) = located {
        p.clone_into(&mut known.path);
    }
    if let Some(d) = fields
        .get("content")
        .and_then(Value::as_array)
        .and_then(|c| c.iter().find_map(diff_of))
    {
        known.diff = Some(d);
    }
}

/// Most characters of either side of a diff kept to show; a bigger one is
/// still a change of that file, only its text is not shown.
const MAX_SIDE: usize = 200_000;

/// The `{type: "diff", path, oldText, newText}` item of a call's content.
fn diff_of(item: &Value) -> Option<FileEdit> {
    if text(item, "type") != Some("diff") {
        return None;
    }
    let path = text(item, "path")?.to_owned();
    let old = item.get("oldText").and_then(Value::as_str);
    let new = item.get("newText").and_then(Value::as_str);
    let small = |s: &str| s.chars().count() <= MAX_SIDE;
    let change = match (old, new) {
        (o, Some(n)) if small(n) && o.is_none_or(small) => {
            Some((o.unwrap_or_default().to_owned(), n.to_owned()))
        }
        _ => None,
    };
    Some(FileEdit {
        path,
        created: old.is_none(),
        change,
    })
}

/// What an `edit` call that completed changed, for the step that shows it.
/// Calls of other kinds (`delete`, `move`, `execute`, `read`) and calls to
/// AnyBot's own MCP server give none.
pub(super) fn edit_of(id: &str, calls: &Calls) -> Option<FileEdit> {
    let known = calls.get(id)?;
    if known.kind != "edit" || known.is_own_mcp() {
        return None;
    }
    let path = known
        .diff
        .as_ref()
        .map(|d| d.path.clone())
        .or_else(|| path_of(known))?;
    Some(FileEdit {
        path,
        created: known.diff.as_ref().is_some_and(|d| d.created),
        change: known.diff.as_ref().and_then(|d| d.change.clone()),
    })
}

fn command_of(raw: &Value) -> Option<String> {
    let c = raw.get("command").or_else(|| raw.get("cmd"))?;
    match c {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Array(a) => {
            let words: Vec<&str> = a.iter().filter_map(Value::as_str).collect();
            (!words.is_empty()).then(|| words.join(" "))
        }
        _ => None,
    }
}

fn path_of(known: &Known) -> Option<String> {
    ["file_path", "path", "filePath", "filename"]
        .iter()
        .find_map(|k| text(&known.raw, k))
        .map(str::to_owned)
        .or_else(|| (!known.path.is_empty()).then(|| known.path.clone()))
}

/// Whether an agent's title of a call says it is of a tool of AnyBot's own MCP server.
pub fn is_own_tool(title: &str) -> bool {
    ["mcp.anybot.", "mcp__anybot__", "anybot: "]
        .iter()
        .any(|p| title.starts_with(p))
}

impl Known {
    /// Whether this is the agent calling a tool of AnyBot's own MCP server
    /// (named `anybot`): the real call is gated and recorded when it comes
    /// through MCP, so the agent's report of it must not count again.
    fn is_own_mcp(&self) -> bool {
        let titled = is_own_tool(&self.title) || self.tool_name.starts_with("mcp__anybot__");
        let named = ["server", "serverName", "server_name"]
            .iter()
            .any(|k| text(&self.raw, k) == Some("anybot"));
        // a call that carries a command or a path is never let through on its title alone
        let plain = command_of(&self.raw).is_none() && path_of(self).is_none();
        (titled || named) && plain
    }
}

/// Whether a `session/request_permission` is for a call to AnyBot's own MCP
/// server (and remember the call).
pub(super) fn is_own_mcp(params: &Value, calls: &mut Calls) -> bool {
    let fields = params.get("toolCall").cloned().unwrap_or(Value::Null);
    let Some(id) = text(&fields, "toolCallId") else {
        return false;
    };
    let known = calls.entry(id.to_owned()).or_default();
    merge(known, &fields);
    let own = known.is_own_mcp();
    if own {
        known.counted = true;
    }
    own
}

/// Whether the call `id` is a bookkeeping tool of this kind of agent that
/// touches nothing of the person's (see [`super::internal`]).
pub(super) fn is_internal(id: &str, calls: &Calls, agent: &str) -> bool {
    calls.get(id).is_some_and(|k| {
        let plain = command_of(&k.raw).is_none() && path_of(k).is_none();
        super::internal::internal(agent, &k.tool_name, &k.kind, plain)
    })
}

/// The AnyBot tool a tool call of the agent counts as, with its arguments.
/// What the rules cannot read becomes `acp_<kind>`, which is asked about.
fn ask_from(id: &str, known: &Known) -> PermissionAsk {
    let kind = if known.kind.is_empty() {
        "other"
    } else {
        &known.kind
    };
    let named = match kind {
        "execute" => command_of(&known.raw).map(|c| ("shell".to_owned(), json!({ "command": c }))),
        "read" => path_of(known).map(|p| ("read_file".to_owned(), json!({ "path": p }))),
        "edit" | "delete" | "move" => {
            path_of(known).map(|p| ("edit_file".to_owned(), json!({ "path": p })))
        }
        _ => None,
    };
    let (tool, args) =
        named.unwrap_or_else(|| (format!("acp_{kind}"), json!({ "title": known.title })));
    PermissionAsk {
        id: id.to_owned(),
        title: known.title.clone(),
        tool,
        args,
        own: false,
    }
}

/// Walk `path` component by component, following every symlink so links inside `folder`
/// pointing outside (including broken links) cannot bypass the own-folder check.
fn resolve_real(path: &std::path::Path) -> Option<std::path::PathBuf> {
    let mut cur = std::path::PathBuf::new();
    for c in path.components() {
        match c {
            std::path::Component::Prefix(p) => cur.push(p.as_os_str()),
            std::path::Component::RootDir => cur.push(c.as_os_str()),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => return None,
            std::path::Component::Normal(name) => {
                cur.push(name);
                if std::fs::symlink_metadata(&cur).is_ok_and(|m| m.is_symlink()) {
                    cur = std::fs::canonicalize(&cur).ok()?;
                }
            }
        }
    }
    Some(cur)
}

/// Whether `ask` only reads or changes files inside `folder`: a file tool
/// whose path, taken from `folder` when relative, stays inside it (no `..`
/// and no symlink pointing outside).
pub(super) fn inside(ask: &PermissionAsk, folder: &std::path::Path) -> bool {
    if ask.tool != "read_file" && ask.tool != "edit_file" {
        return false;
    }
    let Some(path) = ask.args.get("path").and_then(Value::as_str) else {
        return false;
    };
    let path = std::path::Path::new(path);
    if path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return false;
    }
    if let Ok(real_folder) = std::fs::canonicalize(folder) {
        let candidate = match path.strip_prefix(folder) {
            Ok(rel) => real_folder.join(rel),
            Err(_) => real_folder.join(path),
        };
        return resolve_real(&candidate).is_some_and(|real| real.starts_with(&real_folder));
    }
    folder.join(path).starts_with(folder)
}

/// Read a `session/request_permission` (and remember its call).
pub(super) fn ask_of(params: &Value, calls: &mut Calls) -> PermissionAsk {
    let fields = params.get("toolCall").cloned().unwrap_or(Value::Null);
    let id = text(&fields, "toolCallId")
        .unwrap_or("permission")
        .to_owned();
    let known = calls.entry(id.clone()).or_default();
    merge(known, &fields);
    known.counted = true;
    ask_from(&id, known)
}

/// The result a `tool_call` or `tool_call_update` reports once the call is
/// over: its id, and whether it completed (`failed` and `completed` only).
pub(super) fn settled(update: &Value) -> Option<(String, bool)> {
    let kind = update.get("sessionUpdate").and_then(Value::as_str)?;
    if !matches!(kind, "tool_call" | "tool_call_update") {
        return None;
    }
    let ok = match update.get("status").and_then(Value::as_str)? {
        "completed" => true,
        "failed" => false,
        _ => return None,
    };
    Some((text(update, "toolCallId")?.to_owned(), ok))
}

/// Follow a `tool_call` or `tool_call_update`. Returns the call the first
/// time it is seen running or done without anyone having asked about it.
pub(super) fn acted(update: &Value, calls: &mut Calls) -> Option<PermissionAsk> {
    let kind = update.get("sessionUpdate").and_then(Value::as_str)?;
    if !matches!(kind, "tool_call" | "tool_call_update") {
        return None;
    }
    let id = text(update, "toolCallId")?.to_owned();
    let known = calls.entry(id.clone()).or_default();
    merge(known, update);
    let running = matches!(text(update, "status"), Some("in_progress" | "completed"));
    if known.is_own_mcp() {
        known.counted = true;
        return None;
    }
    if known.counted || !running || known.kind == "think" {
        return None;
    }
    known.counted = true;
    Some(ask_from(&id, known))
}

/// The `outcome` to answer with: the agent's option of the wanted kind
/// (`allow_once` before `allow_always`, `reject_once` before `reject_always`),
/// or `cancelled` when it offers none.
pub(super) fn outcome(params: &Value, allow: bool) -> Value {
    let options = params
        .get("options")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let wanted: [&str; 2] = if allow {
        ["allow_once", "allow_always"]
    } else {
        ["reject_once", "reject_always"]
    };
    let pick = wanted.iter().find_map(|w| {
        options
            .iter()
            .find(|o| text(o, "kind") == Some(w))
            .and_then(|o| text(o, "optionId"))
    });
    match pick {
        Some(id) => json!({ "outcome": "selected", "optionId": id }),
        None => json!({ "outcome": "cancelled" }),
    }
}

#[cfg(test)]
mod bug_props_tests;

#[cfg(test)]
mod tests;
