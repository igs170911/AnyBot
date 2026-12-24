//! Whether each external agent's own program is on this computer (never runs the agent itself).

use std::future::Future;
use std::time::Duration;

use tokio::process::Command;

/// `true` when `sh -c 'command -v <name>'` finds `name`; any failure or a slow shell counts as not installed.
pub async fn on_path(name: &str) -> bool {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return false;
    }
    let mut cmd = lookup(name);
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    match tokio::time::timeout(Duration::from_secs(2), cmd.status()).await {
        Ok(Ok(status)) => status.success(),
        _ => false,
    }
}

/// The command that ends well when `name` can be started.
#[cfg(not(windows))]
fn lookup(name: &str) -> Command {
    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(format!("command -v {name}"));
    cmd
}

/// The command that ends well when `name` can be started: only an `.exe` starts by its bare name.
#[cfg(windows)]
fn lookup(name: &str) -> Command {
    let mut cmd = Command::new("where.exe");
    cmd.arg(format!("{name}.exe"));
    cmd
}

/// One flag per program, looked up with `probe` (injectable so tests can use made-up names).
pub async fn flags<F, Fut>(programs: &[&str], probe: F) -> Vec<bool>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = bool>,
{
    let mut out = Vec::with_capacity(programs.len());
    for p in programs {
        out.push(probe((*p).to_string()).await);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn finds_sh_and_misses_a_made_up_name() {
        let r = flags(&["sh", "anybot-no-such-program-zz"], |n| async move {
            on_path(&n).await
        })
        .await;
        assert_eq!(r, [true, false]);
    }

    #[tokio::test]
    async fn refuses_names_that_are_not_plain_words() {
        assert!(!on_path("sh; true").await);
        assert!(!on_path("").await);
    }
}
