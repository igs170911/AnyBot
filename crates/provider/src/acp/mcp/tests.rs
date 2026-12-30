use std::time::Instant;

use super::super::host::{HostCall, ToolReply};
use super::*;

#[test]
fn tool_result_attaches_mcp_image_block_when_present() {
    let plain = tool_result("ok", false, None);
    assert_eq!(plain["content"].as_array().map(Vec::len), Some(1));
    assert_eq!(plain["content"][0]["type"], "text");
    assert_eq!(plain["isError"], false);

    let img = ToolImage {
        mime: "image/jpeg".to_owned(),
        data: b"foo".to_vec(),
    };
    let with_img = tool_result("shot", false, Some(&img));
    assert_eq!(with_img["content"].as_array().map(Vec::len), Some(2));
    assert_eq!(with_img["content"][1]["type"], "image");
    assert_eq!(with_img["content"][1]["mimeType"], "image/jpeg");
    assert_eq!(with_img["content"][1]["data"], "Zm9v");
}

const QUICK: Pace = Pace {
    begin: Duration::from_millis(60),
    beat: Duration::from_millis(40),
};

/// A server whose tool `ask_bot` takes `takes`, for as long as the test runs.
async fn server(takes: Duration) -> McpServer {
    let tool = Tool {
        name: "ask_bot".into(),
        description: "asks".into(),
        parameters: json!({ "type": "object" }),
    };
    let server = McpServer::paced(vec![tool.clone()], QUICK).await.unwrap();
    let (host, mut calls) = HostLink::new();
    server.lend(vec![tool], host);
    tokio::spawn(async move {
        while let Some(call) = calls.recv().await {
            if let HostCall::Tool { reply, .. } = call {
                tokio::time::sleep(takes).await;
                let _ = reply.send(ToolReply {
                    text: "做完了\n第二行".into(),
                    is_error: false,
                    image: None,
                });
            }
        }
    });
    server
}

/// Call the tool, saying `accept`; when the answer began, and all of it.
async fn ask(s: &McpServer, accept: &str, meta: &Value) -> (Duration, String) {
    let body = json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": { "name": "ask_bot", "arguments": {}, "_meta": meta } })
    .to_string();
    let head = format!(
        "POST /mcp HTTP/1.1\r\nAuthorization: Bearer {}\r\nAccept: {accept}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        s.token,
        body.len()
    );
    let mut stream = TcpStream::connect(("127.0.0.1", s.port)).await.unwrap();
    let start = Instant::now();
    stream.write_all(head.as_bytes()).await.unwrap();
    let mut first = [0u8; 15];
    stream.read_exact(&mut first).await.unwrap();
    let began = start.elapsed();
    let mut rest = String::new();
    stream.read_to_string(&mut rest).await.unwrap();
    (began, String::from_utf8_lossy(&first).into_owned() + &rest)
}

const BOTH: &str = "application/json, text/event-stream";
const LONG: Duration = Duration::from_millis(600);

// INV-acp-4: asking a Bot took 179 seconds and the manager was told it timed out (12-30)
#[tokio::test]
async fn a_long_call_begins_its_answer_at_once_says_it_goes_on_and_ends_with_the_result() {
    let s = server(LONG).await;
    let (began, said) = ask(&s, BOTH, &json!({ "progressToken": "p1" })).await;
    assert!(began < LONG / 2, "the answer began after {began:?}");
    assert!(said.contains("Content-Type: text/event-stream"), "{said}");
    let told: Vec<Value> = said
        .lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .map(|d| serde_json::from_str(d).unwrap())
        .collect();
    let (last, beats) = told.split_last().unwrap();
    assert!(beats.len() >= 3, "{said}");
    for (i, b) in beats.iter().enumerate() {
        assert_eq!(b["method"], "notifications/progress");
        assert_eq!(
            b["params"],
            json!({ "progressToken": "p1", "progress": i + 1 })
        );
    }
    assert_eq!(last["id"], 7);
    assert_eq!(last["result"]["content"][0]["text"], "做完了\n第二行");
}

#[tokio::test]
async fn a_client_that_asked_for_no_progress_gets_comments_and_the_result_once() {
    let s = server(LONG).await;
    let (_, said) = ask(&s, BOTH, &Value::Null).await;
    assert!(said.contains(": still going") && !said.contains("notifications/progress"));
    assert_eq!(said.matches("data: ").count(), 1, "{said}");
}

#[tokio::test]
async fn a_quick_call_and_a_client_without_streams_get_plain_json() {
    let quick = server(Duration::ZERO).await;
    let (_, said) = ask(&quick, BOTH, &Value::Null).await;
    assert!(said.contains("Content-Type: application/json"), "{said}");
    let slow = server(Duration::from_millis(200)).await;
    let (_, said) = ask(&slow, "application/json", &Value::Null).await;
    assert!(said.contains("Content-Type: application/json"), "{said}");
    assert!(said.contains("\"id\":7"), "{said}");
}
