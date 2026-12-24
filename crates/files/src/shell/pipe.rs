//! A command run with its output read through pipes into its buffer.

use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;
use tokio::sync::watch;

use super::Prepared;
use crate::jobs::{Job, OutBuf, Screen};
use anybot_tools::ToolContext;

pub(super) fn start_pipe(
    id: u32,
    ctx: &ToolContext,
    p: &Prepared,
    work: &Path,
    strip: &[String],
) -> Result<Arc<Job>, String> {
    let (program, rest) = p.argv.split_first().ok_or("no command")?;
    let mut cmd = Command::new(program);
    cmd.args(rest)
        .current_dir(work)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    anybot_tools::group::own(&mut cmd);
    for name in strip {
        cmd.env_remove(name);
    }
    cmd.envs(p.env.iter().map(|(k, v)| (k, v)));
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let pgid = child.id().and_then(|p| i32::try_from(p).ok()).unwrap_or(0);
    let (tx, rx) = watch::channel(None);
    let job = Arc::new(Job::new(
        id,
        ctx.bot_id,
        p.display.clone(),
        Screen::Pipe(OutBuf::default()),
        pgid,
        rx,
    ));
    let out = child
        .stdout
        .take()
        .map(|s| tokio::spawn(pump(s, job.clone())));
    let err = child
        .stderr
        .take()
        .map(|s| tokio::spawn(pump(s, job.clone())));
    let j = job.clone();
    tokio::spawn(async move {
        let code = child.wait().await.ok().and_then(|s| s.code()).unwrap_or(-1);
        // a program that left a child holding the pipe must not hold us
        for h in [out, err].into_iter().flatten() {
            let _ = tokio::time::timeout(Duration::from_millis(300), h).await;
        }
        tx.send_replace(Some(code));
        j.mark_finished();
    });
    Ok(job)
}

/// Copy what the command writes into its buffer.
async fn pump<R: AsyncRead + Unpin>(mut r: R, job: Arc<Job>) {
    let Screen::Pipe(buf) = &job.screen else {
        return;
    };
    let mut chunk = [0u8; 8192];
    let mut pending: Vec<u8> = Vec::new();
    while let Ok(n) = r.read(&mut chunk).await {
        if n == 0 {
            break;
        }
        pending.extend_from_slice(&chunk[..n]);
        buf.push(&take_text(&mut pending));
    }
    if !pending.is_empty() {
        buf.push(&String::from_utf8_lossy(&pending));
    }
}

/// The text at the start of `bytes`, which keeps a character cut in half.
fn take_text(bytes: &mut Vec<u8>) -> String {
    let mut out = String::new();
    loop {
        match std::str::from_utf8(bytes) {
            Ok(s) => {
                out.push_str(s);
                bytes.clear();
                return out;
            }
            Err(e) => {
                let valid = e.valid_up_to();
                out.push_str(&String::from_utf8_lossy(&bytes[..valid]));
                match e.error_len() {
                    Some(n) => {
                        out.push('\u{FFFD}');
                        bytes.drain(..valid + n);
                    }
                    None => {
                        bytes.drain(..valid);
                        return out;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::take_text;

    #[test]
    fn a_character_cut_in_half_waits_for_its_rest() {
        let mut b = "a\u{e9}".as_bytes().to_vec();
        let last = b.pop().unwrap();
        assert_eq!(take_text(&mut b), "a");
        b.push(last);
        assert_eq!(take_text(&mut b), "\u{e9}");
        let mut bad = vec![b'x', 0xff, b'y'];
        assert_eq!(take_text(&mut bad), "x\u{FFFD}y");
    }
}
