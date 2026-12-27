//! The file a program's bare name starts. Windows itself only starts an `.exe` by its bare name, but Node.js's
//! `npx` and most agents put in with npm are `.cmd` files there, so the name is looked up first.

/// The program to start for `name`, as given everywhere but Windows.
#[cfg(not(windows))]
pub(super) async fn startable(name: &str) -> String {
    std::future::ready(name.to_owned()).await
}

/// The program to start for `name`: the first file on the PATH that Windows can start, or `name` when none is.
#[cfg(windows)]
pub(super) async fn startable(name: &str) -> String {
    if name.contains(['\\', '/', '.', ':']) {
        return name.to_owned();
    }
    // the Node.js AnyBot brought is only there when the computer's own was missing or too old
    let own = std::env::home_dir().map(|h| {
        h.join(anybot_core::needs::NODE_DIR)
            .join(anybot_core::needs::NODE_NPX_CMD)
    });
    if let Some(own) = own.filter(|p| name == "npx" && p.is_file()) {
        return own.display().to_string();
    }
    let out = tokio::process::Command::new("where.exe")
        .arg(name)
        .stdin(std::process::Stdio::null())
        .creation_flags(0x0800_0000)
        .output()
        .await;
    out.ok()
        .and_then(|o| first(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_else(|| name.to_owned())
}

/// The first line of what `where.exe` found that can be started (npm also leaves a shell script without an extension).
#[cfg(any(windows, test))]
fn first(found: &str) -> Option<String> {
    found.lines().map(str::trim).find_map(|l| {
        let end = l.rsplit('.').next()?.to_ascii_lowercase();
        ["exe", "cmd", "bat"]
            .contains(&end.as_str())
            .then(|| l.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::{first, startable};

    #[test]
    fn npm_programs_on_windows_start_by_their_cmd_file() {
        let npx = "C:\\Program Files\\nodejs\\npx\r\nC:\\Program Files\\nodejs\\npx.cmd\r\n";
        assert_eq!(
            first(npx).as_deref(),
            Some("C:\\Program Files\\nodejs\\npx.cmd")
        );
        let claude = "C:\\Users\\a\\.local\\bin\\claude.EXE\r\nC:\\n\\claude.cmd\r\n";
        assert_eq!(
            first(claude).as_deref(),
            Some("C:\\Users\\a\\.local\\bin\\claude.EXE")
        );
        assert_eq!(first("C:\\n\\only-a-script\r\n"), None);
        assert_eq!(first(""), None);
    }

    #[tokio::test]
    async fn a_name_nothing_is_found_for_stays_as_it_is() {
        assert_eq!(startable("no-such-program-zz").await, "no-such-program-zz");
    }
}
