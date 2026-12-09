//! A tool result of an MCP server as what a Bot gets back: text, one picture, and what the steps list shows.

use anybot_tools::{ToolContext, ToolOutput, clip, save_picture};
use base64::Engine;
use serde_json::Value;

use crate::words;

/// Longest text taken from one embedded text resource, in characters.
const RESOURCE_TEXT: usize = 2_000;

/// What a result holds, before pictures are stored.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Parts {
    /// The lines for the model.
    pub text: Vec<String>,
    /// Pictures: mime type and base64 data.
    pub images: Vec<(String, String)>,
    /// The server said the call failed.
    pub is_error: bool,
}

fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn resource(item: &Value) -> String {
    let r = item.get("resource").unwrap_or(&Value::Null);
    let uri = str_of(r, "uri");
    match r.get("text").and_then(Value::as_str) {
        Some(text) => {
            let shown: String = text.chars().take(RESOURCE_TEXT).collect();
            format!("[resource {uri}]\n{shown}")
        }
        None => words::resource_blob(uri, str_of(r, "mimeType")),
    }
}

/// Sort the content of a `tools/call` result; `structured` lets `structuredContent` stand in for missing text
/// (not for a tool with a screen, whose structured data is the screen's alone).
pub(crate) fn parse(result: &Value, structured: bool) -> Parts {
    let mut parts = Parts {
        is_error: result.get("isError").and_then(Value::as_bool) == Some(true),
        ..Parts::default()
    };
    let mut has_text = false;
    let items = result.get("content").and_then(Value::as_array);
    for item in items.into_iter().flatten() {
        match str_of(item, "type") {
            "text" => {
                has_text = true;
                parts.text.push(str_of(item, "text").to_owned());
            }
            "image" => parts.images.push((
                str_of(item, "mimeType").to_owned(),
                str_of(item, "data").to_owned(),
            )),
            "audio" => parts
                .text
                .push(words::audio_left_out(str_of(item, "mimeType"))),
            "resource" => parts.text.push(resource(item)),
            "resource_link" => parts.text.push(words::resource_link(
                str_of(item, "uri"),
                str_of(item, "name"),
            )),
            _ => {}
        }
    }
    // servers often send the same data twice; the structured copy only matters when there is no text
    if let Some(data) = result.get("structuredContent").filter(|d| !d.is_null())
        && !has_text
        && structured
    {
        parts.text.push(data.to_string());
    }
    parts
}

fn extension(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" | "image/jpg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        _ => "png",
    }
}

/// The result of a call for the loop. The first picture is stored like a screenshot is (a file of the thread,
/// shown in the steps list and given to a model that can see); the others are only counted.
pub(crate) async fn to_output(result: &Value, ctx: &ToolContext, structured: bool) -> ToolOutput {
    let mut parts = parse(result, structured);
    let mut detail = None;
    let extra = parts.images.len().saturating_sub(1);
    if let Some((mime, data)) = parts.images.first() {
        let line = match base64::engine::general_purpose::STANDARD.decode(data) {
            Ok(bytes) => {
                let name = format!("mcp-{}.{}", ctx.call_id.replace('/', "_"), extension(mime));
                match save_picture(ctx, &bytes, name.clone(), false).await {
                    Ok(d) => {
                        detail = Some(d);
                        words::image_saved(&name)
                    }
                    Err(why) => words::image_lost(&why),
                }
            }
            Err(e) => words::image_lost(&e.to_string()),
        };
        parts.text.push(line);
    }
    if extra > 0 {
        parts.text.push(words::images_left_out(extra));
    }
    let text = if parts.text.is_empty() {
        let empty = if parts.is_error {
            words::FAILED_NO_TEXT
        } else {
            words::EMPTY
        };
        empty.to_owned()
    } else {
        clip(&parts.text.join("\n"))
    };
    let out = if parts.is_error {
        ToolOutput::error(text)
    } else {
        ToolOutput::ok(text)
    };
    match detail {
        Some(d) => out.with_detail(d),
        None => out,
    }
}

#[cfg(test)]
mod tests {
    use anybot_tools::test_support::setup;
    use serde_json::json;

    use super::*;

    #[test]
    fn text_resources_and_links_become_short_lines() {
        let r = json!({"content": [
            {"type": "text", "text": "hello"},
            {"type": "resource", "resource": {"uri": "file:///a", "text": "body"}},
            {"type": "resource", "resource": {"uri": "file:///b", "mimeType": "image/png", "blob": "AAAA"}},
            {"type": "resource_link", "uri": "https://x/y", "name": "doc"},
            {"type": "audio", "data": "AA", "mimeType": "audio/wav"},
        ]});
        let p = parse(&r, true);
        assert_eq!(p.text[0], "hello");
        assert_eq!(p.text[1], "[resource file:///a]\nbody");
        assert!(p.text[2].contains("binary data left out"));
        assert_eq!(p.text[3], "[resource doc: https://x/y]");
        assert!(p.text[4].contains("audio/wav"));
        assert!(!p.is_error);
    }

    #[test]
    fn structured_content_is_text_only_when_there_is_none() {
        let both =
            json!({"content": [{"type": "text", "text": "x"}], "structuredContent": {"a": 1}});
        assert_eq!(parse(&both, true).text, vec!["x"]);
        let only = json!({"content": [], "structuredContent": {"a": 1}});
        assert_eq!(parse(&only, true).text, vec![r#"{"a":1}"#]);
        assert!(parse(&only, false).text.is_empty());
    }

    #[tokio::test]
    async fn an_error_result_is_an_error_output_and_an_empty_one_says_so() {
        let s = setup("mcp-output-error", 1).await;
        let (ctx, _stop) = s.ctx("c/1");
        let err = to_output(
            &json!({"isError": true, "content": [{"type": "text", "text": "boom"}]}),
            &ctx,
            true,
        )
        .await;
        assert!(err.is_error && err.text == "boom");
        let none = to_output(&json!({"isError": true}), &ctx, true).await;
        assert!(none.is_error && none.text == words::FAILED_NO_TEXT);
        let empty = to_output(&json!({"content": []}), &ctx, true).await;
        assert!(!empty.is_error && empty.text == words::EMPTY);
    }

    #[tokio::test]
    async fn the_first_picture_becomes_a_file_with_a_detail_and_the_rest_are_counted() {
        let s = setup("mcp-output-image", 1).await;
        let (ctx, _stop) = s.ctx("c/2");
        let png = base64::engine::general_purpose::STANDARD.encode(b"\x89PNG not really");
        let r = json!({"content": [
            {"type": "image", "data": png, "mimeType": "image/png"},
            {"type": "image", "data": png, "mimeType": "image/png"},
        ]});
        let out = to_output(&r, &ctx, true).await;
        let detail = out.detail.unwrap_or_default();
        assert_eq!(detail["kind"], "file");
        assert!(
            out.text.contains("image saved as the file mcp-c_2.png"),
            "{}",
            out.text
        );
        assert!(out.text.contains("1 more image"));
        let bad = to_output(
            &json!({"content": [{"type": "image", "data": "%%%", "mimeType": "image/png"}]}),
            &ctx,
            true,
        )
        .await;
        assert!(bad.detail.is_none() && bad.text.contains("could not be used"));
    }
}
