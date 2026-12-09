//! MCP Apps (the `io.modelcontextprotocol/ui` extension): what a tool's `_meta.ui` says, and the detail a call of
//! a tool with a screen leaves for the chat, which draws that screen under the answer.

use serde_json::{Map, Value, json};

/// The extension's identifier, as the client advertises it in `initialize`.
pub const EXTENSION: &str = "io.modelcontextprotocol/ui";
/// The only kind of screen there is: an HTML page that speaks the extension's protocol.
pub const MIME: &str = "text/html;profile=mcp-app";

/// Longest text of one content block the screen is given, in characters.
const TEXT_MAX: usize = 16_000;
/// Content blocks are kept until their JSON reaches this many bytes; one block alone may not be bigger.
const CONTENT_MAX: usize = 512 * 1024;
/// `structuredContent` bigger than this (as JSON) is left out.
const STRUCTURED_MAX: usize = 256 * 1024;
/// A result's `_meta` bigger than this is left out.
const META_MAX: usize = 16 * 1024;

/// What a tool's `_meta.ui` says (or the deprecated flat `_meta["ui/resourceUri"]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UiMeta {
    /// The `ui://` page that shows the tool's result.
    pub resource_uri: Option<String>,
    /// A Bot may see and call it.
    pub model: bool,
    /// The page of a tool of the same server may call it.
    pub app: bool,
}

impl Default for UiMeta {
    fn default() -> Self {
        Self {
            resource_uri: None,
            model: true,
            app: true,
        }
    }
}

/// Read `_meta.ui` of a `tools/list` entry; visibility is `["model", "app"]` when it is not a list.
pub(crate) fn ui_meta(tool: &Value) -> UiMeta {
    let meta = &tool["_meta"];
    let ui = &meta["ui"];
    let resource_uri = ui["resourceUri"]
        .as_str()
        .or_else(|| meta["ui/resourceUri"].as_str())
        .filter(|u| u.starts_with("ui://"))
        .map(str::to_owned);
    let (model, app) = match ui.get("visibility").and_then(Value::as_array) {
        Some(list) => {
            let has = |who: &str| list.iter().any(|v| v.as_str() == Some(who));
            (has("model"), has("app"))
        }
        None => (true, true),
    };
    UiMeta {
        resource_uri,
        model,
        app,
    }
}

fn json_len(v: &Value) -> usize {
    serde_json::to_string(v).map_or(usize::MAX, |s| s.len())
}

/// One content block as the screen gets it: long text cut, too big a block left out.
fn block(item: &Value) -> Option<Value> {
    let mut item = item.clone();
    if let Some(text) = item.get("text").and_then(Value::as_str)
        && text.chars().count() > TEXT_MAX
    {
        item["text"] = json!(text.chars().take(TEXT_MAX).collect::<String>());
    }
    (json_len(&item) <= CONTENT_MAX).then_some(item)
}

/// A `tools/call` result trimmed to what a screen needs: content, `structuredContent`, `isError`, `_meta`.
pub(crate) fn for_screen(result: &Value) -> Value {
    let mut out = Map::new();
    let mut kept = Vec::new();
    let mut size = 0;
    for item in result
        .get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(b) = block(item) else { continue };
        size += json_len(&b);
        if size > CONTENT_MAX {
            break;
        }
        kept.push(b);
    }
    out.insert("content".into(), Value::Array(kept));
    if let Some(s) = result.get("structuredContent").filter(|s| s.is_object())
        && json_len(s) <= STRUCTURED_MAX
    {
        out.insert("structuredContent".into(), s.clone());
    }
    if result.get("isError").and_then(Value::as_bool) == Some(true) {
        out.insert("isError".into(), json!(true));
    }
    if let Some(m) = result.get("_meta").filter(|m| m.is_object())
        && json_len(m) <= META_MAX
    {
        out.insert("_meta".into(), m.clone());
    }
    Value::Object(out)
}

/// Where a call of a tool with a screen came from.
pub(crate) struct Origin<'a> {
    pub server_id: i64,
    pub server: &'a str,
    /// The server's own name for the tool.
    pub tool: &'a str,
    pub resource_uri: &'a str,
}

/// The detail of a call of a tool with a screen: everything the chat needs to draw it again later.
/// `result` is `None` when the call never got an answer; a stored picture of the result rides along.
pub(crate) fn detail(
    origin: &Origin<'_>,
    args: &Value,
    result: Option<&Value>,
    picture: Option<Value>,
) -> Value {
    let mut d = json!({
        "kind": "mcp_app",
        "server_id": origin.server_id,
        "server": origin.server,
        "tool": origin.tool,
        "resource_uri": origin.resource_uri,
        "args": if args.is_object() { args.clone() } else { json!({}) },
        "result": result.map(for_screen),
    });
    if let Some(p) = picture {
        d["picture"] = p;
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nested_meta_is_read_and_visibility_defaults_to_both() {
        let t = json!({"name": "a", "_meta": {"ui": {"resourceUri": "ui://x/a.html"}}});
        let m = ui_meta(&t);
        assert_eq!(m.resource_uri.as_deref(), Some("ui://x/a.html"));
        assert!(m.model && m.app);
        assert_eq!(ui_meta(&json!({"name": "plain"})), UiMeta::default());
    }

    #[test]
    fn the_flat_deprecated_key_is_accepted_and_other_schemes_are_not() {
        let flat = json!({"_meta": {"ui/resourceUri": "ui://x/b"}});
        assert_eq!(ui_meta(&flat).resource_uri.as_deref(), Some("ui://x/b"));
        let web = json!({"_meta": {"ui": {"resourceUri": "https://x/b"}}});
        assert!(ui_meta(&web).resource_uri.is_none());
    }

    #[test]
    fn an_app_only_tool_is_not_for_the_model() {
        let t = json!({"_meta": {"ui": {"visibility": ["app"]}}});
        let m = ui_meta(&t);
        assert!(!m.model && m.app);
        let model_only = ui_meta(&json!({"_meta": {"ui": {"visibility": ["model"]}}}));
        assert!(model_only.model && !model_only.app);
    }

    #[test]
    fn the_screen_gets_cut_text_structured_content_and_the_error_flag() {
        let long = "x".repeat(TEXT_MAX + 10);
        let r = json!({
            "content": [{"type": "text", "text": long}, {"type": "image", "data": "A".repeat(CONTENT_MAX), "mimeType": "image/png"}],
            "structuredContent": {"count": 3},
            "isError": true,
            "_meta": {"k": 1},
        });
        let s = for_screen(&r);
        let content = s["content"].as_array().unwrap();
        assert_eq!(content.len(), 1);
        assert_eq!(content[0]["text"].as_str().unwrap().len(), TEXT_MAX);
        assert_eq!(s["structuredContent"]["count"], 3);
        assert_eq!(s["isError"], true);
        assert_eq!(s["_meta"]["k"], 1);
        let huge = json!({"structuredContent": {"a": "b".repeat(STRUCTURED_MAX)}});
        assert!(for_screen(&huge).get("structuredContent").is_none());
    }

    #[test]
    fn the_detail_names_the_server_the_tool_the_page_and_the_call() {
        let o = Origin {
            server_id: 4,
            server: "fake",
            tool: "show_counter",
            resource_uri: "ui://counter/app.html",
        };
        let d = detail(
            &o,
            &json!({"start": 2}),
            None,
            Some(json!({"kind": "file"})),
        );
        assert_eq!(d["kind"], "mcp_app");
        assert_eq!(d["server_id"], 4);
        assert_eq!(d["args"]["start"], 2);
        assert!(d["result"].is_null());
        assert_eq!(d["picture"]["kind"], "file");
        let odd = detail(&o, &json!(3), Some(&json!({"content": []})), None);
        assert_eq!(odd["args"], json!({}));
        assert_eq!(odd["result"]["content"], json!([]));
    }
}
