//! Running a tool on a hand: sign the call, send it, collect the pieces of the answer (FR-mach-8, FR-mach-14).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anybot_store::{NewFile, machine_ref};
use anybot_tools::{ToolContext, ToolOutput};
use base64::Engine;
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc;

use super::{Hub, Live, asked, lock, now_ms};
use crate::proto::PROGRESS;
use crate::{Msg, sign, words};

/// How long a hand gets to answer a call that was cancelled.
const CANCEL_WAIT: Duration = Duration::from_secs(5);

static CALLS: AtomicU64 = AtomicU64::new(0);

/// What the hand sent back for one call.
struct Gathered {
    out: ToolOutput,
    /// A file that came with it (`send_file`), and where it was put down.
    file: Option<PathBuf>,
}

/// `args` without `machine`: on the hand the machine is always itself.
fn on_hand(args: &Value) -> Value {
    let mut args = args.clone();
    if let Some(map) = args.as_object_mut() {
        map.remove("machine");
    }
    args
}

impl Hub {
    /// The connected hand `id` if it has sent a beat lately, else the sentence that says it is offline (FR-mach-14).
    pub(super) async fn alive(&self, id: i64) -> Result<Arc<Live>, String> {
        let live = lock(&self.inner.live).get(&id).cloned();
        match live.filter(|_| self.is_online(id)) {
            Some(l) => Ok(l),
            None => {
                let m = self.inner.db.get_machine(id).await.ok().flatten();
                let name = m
                    .as_ref()
                    .map_or_else(|| id.to_string(), |m| m.name.clone());
                let minutes = m
                    .and_then(|m| m.last_seen_ms)
                    .map(|t| ((now_ms() - t) / 60_000).max(0));
                Err(words::offline(&name, minutes))
            }
        }
    }

    /// Run `tool` with `args` on the hand `id` and wait for what it says. The
    /// gate's permit in `ctx` is checked first and replaced by one signed for
    /// that hand's session; a hand that is offline answers at once and the
    /// call is not kept for later. A file the tool sends (`send_file`) is
    /// brought over and put in the host's own files.
    pub async fn call(&self, id: i64, tool: &str, args: Value, mut ctx: ToolContext) -> ToolOutput {
        let live = match self.alive(id).await {
            Ok(l) => l,
            Err(why) => return ToolOutput::error(why),
        };
        if let Err(why) = self.inner.check.verify(tool, &args, &ctx) {
            return ToolOutput::error(words::refused(&why));
        }
        if tool == "browser" {
            lock(&live.tabs).insert(ctx.thread_id, std::time::Instant::now());
        }
        let args_asked = args.clone();
        let args = on_hand(&args);
        let call = format!("{}-{}", ctx.call_id, CALLS.fetch_add(1, Ordering::Relaxed));
        let permit = sign(&live.key, ctx.bot_id, &ctx.call_id, tool, &args, now_ms());
        let mut rx = live.calls.open(&call);
        let closed = lock(&self.inner.closed).clone();
        let shut = closed
            .map(|c| c.closed_on(ctx.bot_id, &machine_ref(id)))
            .unwrap_or_default();
        let msg = Msg::Call {
            id: call.clone(),
            tool: tool.to_owned(),
            args,
            permit,
            bot_id: ctx.bot_id,
            thread_id: ctx.thread_id,
            turn_id: ctx.turn_id,
            step: ctx.step,
            call_id: ctx.call_id.clone(),
            deny_read: shut.deny_read,
            deny_write: shut.deny_write,
        };
        if live.out.send(msg).await.is_err() {
            live.calls.close(&call);
            return ToolOutput::error(words::lost(&live.name));
        }
        let rule = asked::Rule::of(tool, &args_asked);
        let got = self.gather(&live, &call, &mut rx, (&mut ctx, rule)).await;
        live.calls.close(&call);
        match got.file {
            Some(tmp) => bring_in(&ctx, id, got.out, tmp).await,
            None => got.out,
        }
    }

    /// Collect the pieces of the answer to `call`, passing the user's stop on.
    async fn gather(
        &self,
        live: &Live,
        call: &str,
        rx: &mut mpsc::UnboundedReceiver<Msg>,
        (ctx, rule): (&mut ToolContext, Arc<asked::Rule>),
    ) -> Gathered {
        let mut asks: tokio::task::JoinSet<()> = tokio::task::JoinSet::new();
        let mut pieces: Vec<String> = Vec::new();
        let mut file: Option<PathBuf> = None;
        let mut cancelled = false;
        let out = loop {
            let next = if cancelled {
                match tokio::time::timeout(CANCEL_WAIT, rx.recv()).await {
                    Ok(m) => m,
                    Err(_) => break ToolOutput::error(words::STOPPED),
                }
            } else {
                tokio::select! {
                    m = rx.recv() => m,
                    () = ctx.cancelled() => {
                        let _ = live.out.send(Msg::Cancel { id: call.to_owned() }).await;
                        cancelled = true;
                        continue;
                    }
                }
            };
            match next {
                Some(Msg::Stream { kind, data, .. }) if kind == PROGRESS => {
                    ctx.progress(&data).await;
                }
                Some(Msg::Chunk { text, .. }) => pieces.push(text),
                Some(Msg::Ask {
                    req, what, body, ..
                }) => {
                    let (hub, out) = (self.clone(), live.out.clone());
                    let (machine, c, rule) = (live.id, ctx.clone(), rule.clone());
                    asks.spawn(async move {
                        let body = hub.answer(machine, &c, &rule, &what, body).await;
                        let _ = out.send(Msg::Answer { req, body }).await;
                    });
                }
                Some(Msg::Blob { data, seq, .. }) => {
                    if let Err(why) = put_down(ctx, call, &mut file, &data, seq).await {
                        break ToolOutput::error(why);
                    }
                }
                Some(Msg::Done {
                    is_error, detail, ..
                }) => {
                    break ToolOutput {
                        text: pieces.concat(),
                        is_error,
                        detail,
                    };
                }
                Some(_) => {}
                None => break ToolOutput::error(words::lost(&live.name)),
            }
        };
        if out.is_error
            && let Some(tmp) = file.take()
        {
            let _ = tokio::fs::remove_file(tmp).await;
        }
        Gathered { out, file }
    }
}

/// Put one piece of a file down in a temporary file of the host's files folder.
async fn put_down(
    ctx: &ToolContext,
    call: &str,
    file: &mut Option<PathBuf>,
    data: &str,
    seq: u32,
) -> Result<(), String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|e| words::file_failed(&e.to_string()))?;
    let dir = ctx.db.files_folder();
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| words::file_failed(&e.to_string()))?;
    let path = file
        .get_or_insert_with(|| dir.join(format!("tmp-hand-{call}")))
        .clone();
    let mut f = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(seq > 0)
        .truncate(seq == 0)
        .open(&path)
        .await
        .map_err(|e| words::file_failed(&e.to_string()))?;
    f.write_all(&bytes)
        .await
        .map_err(|e| words::file_failed(&e.to_string()))
}

/// The file the hand sent, put in the host's own files as coming from `machine`; the result then points at the host's copy.
async fn bring_in(ctx: &ToolContext, machine: i64, out: ToolOutput, tmp: PathBuf) -> ToolOutput {
    let name = out
        .detail
        .as_ref()
        .and_then(|d| d["file"]["name"].as_str())
        .unwrap_or("file")
        .to_owned();
    let new = NewFile {
        name,
        bot_id: ctx.bot_id,
        thread_id: Some(ctx.thread_id),
        machine: machine_ref(machine),
    };
    match ctx.db.import_file(tmp, new, true).await {
        Ok(row) => {
            let detail = json!({ "kind": "file", "file": {
                "id": row.id, "name": row.name, "bytes": row.bytes, "mime": row.mime,
                "kind": row.kind, "sha256": row.sha256,
            } });
            ToolOutput::ok(out.text).with_detail(detail)
        }
        Err(e) => ToolOutput::error(words::file_failed(&e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use anybot_tools::test_support::{AcceptAll, setup};

    use super::*;
    use crate::Timing;

    // FR-mach-14
    #[tokio::test]
    async fn a_machine_that_never_connected_is_offline_and_the_call_is_not_kept() {
        let s = setup("machine-offline", 0).await;
        let id =
            s.db.add_machine(
                "nas".into(),
                "h".into(),
                String::new(),
                "{}".into(),
                "1".into(),
            )
            .await
            .unwrap();
        let hub = Hub::new(s.db.clone(), Arc::new(AcceptAll), Timing::default());
        let (ctx, _stop) = s.ctx("c1");
        let out = hub.call(id, "shell", serde_json::json!({}), ctx).await;
        assert!(out.is_error && out.text.contains("nas"), "{}", out.text);
        assert!(!hub.is_online(id));
        assert!(hub.online().is_empty());
    }

    #[test]
    fn the_machine_is_dropped_from_what_the_hand_gets() {
        let args = json!({"path": "a", "machine": "2"});
        assert_eq!(on_hand(&args), json!({"path": "a"}));
        assert_eq!(on_hand(&json!("text")), json!("text"));
    }
}
