//! A stand-in for `cua-driver mcp` for the tests: answers the calls the screen
//! backend makes from recorded replies (`tests/fixtures/cua/`), writes a plain
//! screenshot, and notes every action it is asked to do in `<this program>.log`.

use std::io::{BufRead, Write};

use anybot_screen::Frame;
use serde_json::{Value, json};

const LIST_WINDOWS: &str = include_str!("../../tests/fixtures/cua/list_windows.json");
const WINDOW_STATE: &str = include_str!("../../tests/fixtures/cua/window_state.json");

fn plain(text: &str) -> Value {
    json!({"content": [{"type": "text", "text": text}], "structuredContent": {}})
}

/// The lines of the file `name` next to this program: what a test says is broken or not installed here.
fn listed(name: &str) -> Vec<String> {
    std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::read_to_string(p.with_file_name(name)).ok())
        .map(|s| s.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

fn reply(tool: &str, args: &Value) -> Value {
    let name = args.get("name").and_then(Value::as_str).unwrap_or("");
    match tool {
        _ if listed("tools-broken").iter().any(|t| t == tool) => {
            json!({"content": [{"type": "text", "text": "broken"}], "isError": true})
        }
        "launch_app" if listed("programs-missing").iter().any(|p| p == name) => {
            let why = format!(
                "Failed to launch: '{name}' is not an executable on PATH and matches no installed .desktop application."
            );
            json!({"content": [{"type": "text", "text": why}], "isError": true})
        }
        // the person's own clipboard text
        "clipboard_read" => {
            json!({"content": [{"type": "text", "text": "ok"}], "structuredContent": {"text": "mine"}})
        }
        // a test's own windows (a file next to the program), or the recorded ones
        "list_windows" => {
            let own = std::env::current_exe()
                .ok()
                .and_then(|p| std::fs::read_to_string(p.with_file_name("windows.json")).ok());
            serde_json::from_str(own.as_deref().unwrap_or(LIST_WINDOWS)).unwrap_or_default()
        }
        // a test's own window (a file next to the program), or the recorded one
        "get_window_state" => {
            let own = std::env::current_exe().ok().and_then(|p| {
                // a test may have the tree a deeper walk finds in a file of its own
                let deep = args.get("max_elements").and_then(Value::as_u64) > Some(400);
                let whole = p.with_file_name("window_state_whole.json");
                let file = if deep && whole.is_file() {
                    whole
                } else {
                    p.with_file_name("window_state.json")
                };
                std::fs::read_to_string(file).ok()
            });
            serde_json::from_str(own.as_deref().unwrap_or(WINDOW_STATE)).unwrap_or_default()
        }
        "get_desktop_state" => {
            if let Some(file) = args.get("screenshot_out_file").and_then(Value::as_str) {
                let _ = std::fs::write(file, Frame::new(1280, 800, [10, 20, 30, 255]).to_png());
            }
            json!({"content": [{"type": "text", "text": "ok"}],
                "structuredContent": {"screen_width": 1280, "screen_height": 800}})
        }
        "check_permissions" => {
            // a file next to the program says what the user has not switched on yet
            let given = std::env::current_exe()
                .map(|p| p.with_file_name("permissions-missing"))
                .is_ok_and(|f| !f.exists());
            json!({"content": [{"type": "text", "text": "permissions"}],
                "structuredContent": {"accessibility": true, "screen_recording": given}})
        }
        "launch_app" if args.get("name").and_then(Value::as_str) == Some("slow") => {
            json!({"content": [{"type": "text", "text": "window could not be confirmed in time"}],
                "isError": true})
        }
        "launch_app" if args.get("name").and_then(Value::as_str) == Some("bad") => {
            json!({"content": [{"type": "text", "text": "no such program"}], "isError": true})
        }
        "type_text" if args.get("text").and_then(Value::as_str) == Some("refuse") => {
            json!({"content": [{"type": "text", "text": "no"}],
                "structuredContent": {"effect": "refused"}})
        }
        "press_key" if args.get("key").and_then(Value::as_str) == Some("Boom") => {
            json!({"content": [{"type": "text", "text": "Background delivery is not available"}],
                "isError": true})
        }
        _ => plain("ok"),
    }
}

fn main() {
    let first = std::env::args().nth(1).unwrap_or_default();
    let log = std::env::current_exe()
        .map(|p| p.with_extension("log"))
        .ok();
    if first != "mcp" {
        // `telemetry disable` is a plain run: note it so a test can count it (#A)
        if first == "telemetry"
            && let Some(log) = &log
            && let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log)
        {
            let _ = writeln!(
                f,
                "telemetry {}",
                std::env::args().nth(2).unwrap_or_default()
            );
        }
        return;
    }
    let mut out = std::io::stdout();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some(id) = msg.get("id") else { continue };
        let result = if msg.get("method").and_then(Value::as_str) == Some("tools/call") {
            let p = msg.get("params").cloned().unwrap_or_default();
            let tool = p.get("name").and_then(Value::as_str).unwrap_or("");
            let args = p.get("arguments").cloned().unwrap_or_default();
            if let Some(log) = &log
                && let Ok(mut f) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(log)
            {
                let _ = writeln!(f, "{tool} {args}");
            }
            match tool {
                // a driver that dies in the middle of a call, one that says a protocol error, one that talks to itself
                "die" => std::process::exit(0),
                "rpcerr" => {
                    let e = json!({"jsonrpc": "2.0", "id": id, "error": {"message": "boom"}});
                    let _ = writeln!(out, "{e}");
                    let _ = out.flush();
                    continue;
                }
                "junk" => {
                    let _ = writeln!(out, "not json at all");
                }
                _ => {}
            }
            reply(tool, &args)
        } else {
            json!({})
        };
        let _ = writeln!(
            out,
            "{}",
            json!({"jsonrpc": "2.0", "id": id, "result": result})
        );
        let _ = out.flush();
    }
}
