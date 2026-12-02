//! Level A: the agent's `fs/*` and `terminal/*` requests are done by AnyBot's
//! own tools (`read_file`, `edit_file`, `shell`) through the loop, so they
//! pass the gate, the sandbox and the secret masking and count as steps like
//! any other tool call (FR-prov-15, NFR-prov-4). What the Bot may not use,
//! or any request when no loop is listening, is refused.

use std::collections::HashMap;

use serde_json::{Value, json};
use tokio::sync::mpsc;

use super::Live;
use super::host::HostLink;
use super::turn::{Step, stopped};
use crate::types::Event;

/// What a finished command left, kept for `terminal/output`.
#[derive(Debug, Clone)]
pub(super) struct Terminal {
    output: String,
    code: i64,
}

/// The commands of this session by the terminal id given to the agent.
pub(super) type Terminals = HashMap<String, Terminal>;

/// Whether `method` is one of the client methods this level answers.
pub(super) fn is_client(method: &str) -> bool {
    method.starts_with("fs/") || method.starts_with("terminal/")
}

/// The tools that must be on offer for the client methods to work.
const TOOLS: [&str; 3] = ["read_file", "edit_file", "shell"];

/// Whether a session with these tools can do the client methods.
pub(super) fn usable(offered: &[String]) -> bool {
    TOOLS.iter().all(|t| offered.iter().any(|o| o == t))
}

fn text<'a>(params: &'a Value, key: &str) -> Option<&'a str> {
    params.get(key).and_then(Value::as_str)
}

/// `read_file` numbers its lines (`  12<TAB>text`); the agent gets the file.
fn plain(numbered: &str) -> String {
    let rows: Vec<&str> = numbered
        .lines()
        .map(|line| match line.split_once('\t') {
            Some((n, rest))
                if !n.trim().is_empty() && n.trim().chars().all(|c| c.is_ascii_digit()) =>
            {
                rest
            }
            _ => line,
        })
        .collect();
    rows.join("\n")
}

fn quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\\''"))
}

/// The command line for `terminal/create`: the command, its arguments
/// quoted, in `cwd` if one is given.
fn command_line(params: &Value) -> Option<String> {
    let mut line = text(params, "command")
        .filter(|c| !c.is_empty())?
        .to_owned();
    for arg in params
        .get("args")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        line.push(' ');
        line.push_str(&quote(arg));
    }
    Some(match text(params, "cwd").filter(|c| !c.is_empty()) {
        Some(cwd) => format!("cd {} && {line}", quote(cwd)),
        None => line,
    })
}

/// Why a request got an error answer.
struct Refused(String);

/// Run `name` through the loop; `None` if the user stopped the turn.
async fn run_tool(
    live: &Live,
    host: Option<&HostLink>,
    tx: &mpsc::Sender<Event>,
    (name, args): (&str, Value),
) -> Option<Result<(String, bool), Refused>> {
    let Some(host) = host.filter(|_| live.offered.iter().any(|o| o == name)) else {
        return Some(Err(Refused(crate::words::CHAT_ONLY.to_owned())));
    };
    let reply = tokio::select! {
        () = tx.closed() => return None,
        r = host.tool(name.to_owned(), args) => r,
    };
    Some(match reply {
        Some(r) => Ok((r.text, r.is_error)),
        None => Err(Refused("The turn was stopped.".to_owned())),
    })
}

fn fail(r: Result<(String, bool), Refused>) -> Result<String, Refused> {
    match r {
        Ok((text, false)) => Ok(text),
        Ok((text, true)) | Err(Refused(text)) => Err(Refused(text)),
    }
}

/// The answer to one client request: `None` if the user stopped the turn.
async fn answer(
    live: &mut Live,
    host: Option<&HostLink>,
    tx: &mpsc::Sender<Event>,
    (method, params): (&str, &Value),
) -> Option<Result<Value, Refused>> {
    let id_of = |p: &Value| text(p, "terminalId").map(str::to_owned);
    Some(match method {
        "fs/read_text_file" => {
            let mut args = json!({ "path": text(params, "path").unwrap_or_default() });
            args["offset"] = params.get("line").cloned().unwrap_or(Value::Null);
            args["limit"] = params.get("limit").cloned().unwrap_or(Value::Null);
            let got = run_tool(live, host, tx, ("read_file", args)).await?;
            fail(got).map(|t| json!({ "content": plain(&t) }))
        }
        "fs/write_text_file" => {
            let args = json!({ "path": text(params, "path").unwrap_or_default(),
                "old_text": "", "new_text": text(params, "content").unwrap_or_default() });
            let got = run_tool(live, host, tx, ("edit_file", args)).await?;
            fail(got).map(|_| Value::Null)
        }
        "terminal/create" => {
            let Some(command) = command_line(params) else {
                return Some(Err(Refused("terminal/create needs a command".to_owned())));
            };
            let got = run_tool(live, host, tx, ("shell", json!({ "command": command }))).await?;
            // a refused or failed command is shown as its output and a code
            let (output, code) = match got {
                Ok((t, failed)) => (t, i64::from(failed)),
                Err(Refused(why)) => return Some(Err(Refused(why))),
            };
            let tid = format!("t{}", live.terminals.len() + 1);
            live.terminals
                .insert(tid.clone(), Terminal { output, code });
            Ok(json!({ "terminalId": tid }))
        }
        "terminal/output" | "terminal/wait_for_exit" | "terminal/kill" | "terminal/release" => {
            let known = id_of(params).and_then(|t| live.terminals.get(&t).cloned());
            let Some(done) = known else {
                return Some(Err(Refused("no such terminal".to_owned())));
            };
            Ok(match method {
                "terminal/output" => json!({ "output": done.output, "truncated": false,
                    "exitStatus": { "exitCode": done.code } }),
                "terminal/wait_for_exit" => json!({ "exitCode": done.code }),
                _ => {
                    if method == "terminal/release" {
                        id_of(params).map(|t| live.terminals.remove(&t));
                    }
                    json!({})
                }
            })
        }
        other => Err(Refused(format!("unknown method {other}"))),
    })
}

/// Serve one client request of the agent and answer it.
pub(super) async fn serve(
    live: &mut Live,
    host: Option<&HostLink>,
    (rid, method, params): (Value, &str, Value),
    prompt_id: u64,
    tx: &mpsc::Sender<Event>,
) -> Step {
    live.client_used = true;
    let Some(done) = answer(live, host, tx, (method, &params)).await else {
        return Step::Over(stopped(live, prompt_id).await);
    };
    let _ = match done {
        Ok(result) => live.peer.reply(rid, result).await,
        Err(Refused(why)) => live.peer.reply_error(rid, -32000, &why).await,
    };
    Step::Go
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{command_line, is_client, plain, usable};

    #[test]
    fn line_numbers_are_taken_off_what_the_file_tool_returns() {
        assert_eq!(
            plain("     1\tone\n    12\ttwo\twith tab\nnote: more"),
            "one\ntwo\twith tab\nnote: more"
        );
        assert_eq!(plain("(empty)"), "(empty)");
    }

    #[test]
    fn a_terminal_command_is_quoted_and_runs_in_its_folder() {
        let p = json!({ "command": "ls", "args": ["-la", "it's"], "cwd": "/tmp/a b" });
        assert_eq!(
            command_line(&p).as_deref(),
            Some("cd '/tmp/a b' && ls '-la' 'it'\\''s'")
        );
        assert_eq!(
            command_line(&json!({ "command": "pwd" })).as_deref(),
            Some("pwd")
        );
        assert!(command_line(&json!({})).is_none());
    }

    #[test]
    fn only_files_and_terminals_are_client_methods() {
        assert!(is_client("fs/read_text_file") && is_client("terminal/create"));
        assert!(!is_client("session/request_permission"));
        let tools = |n: &[&str]| n.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert!(usable(&tools(&["read_file", "edit_file", "shell", "list"])));
        assert!(!usable(&tools(&["read_file", "shell"])));
    }
}
