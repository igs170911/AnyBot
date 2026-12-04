//! The launchd agent that starts `AnyBot Hand.app` when the user logs in and
//! again whenever it dies (FR-mach-23). A LaunchAgent, not a LaunchDaemon: the
//! hand has to run inside the user's desktop session to see the screen.

use std::path::{Path, PathBuf};

use super::app;

/// The agent's label, also the plist's file name without `.plist`.
pub(super) const LABEL: &str = "com.anybot.hand";

/// `text` as the content of a plist `<string>`.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The plist that starts `program` as the hand of `dir`.
pub(super) fn agent_text(program: &Path, dir: &Path) -> String {
    let arg = |s: &str| format!("\t\t<string>{}</string>\n", escape(s));
    let log = dir.join("hand.log");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n\
         <dict>\n\
         \t<key>Label</key>\n\t<string>{LABEL}</string>\n\
         \t<key>ProgramArguments</key>\n\t<array>\n{}{}{}{}\t</array>\n\
         \t<key>RunAtLoad</key>\n\t<true/>\n\
         \t<key>KeepAlive</key>\n\t<true/>\n\
         \t<key>ThrottleInterval</key>\n\t<integer>5</integer>\n\
         \t<key>StandardErrorPath</key>\n\t<string>{}</string>\n\
         \t<key>StandardOutPath</key>\n\t<string>{}</string>\n\
         </dict>\n\
         </plist>\n",
        arg(&program.to_string_lossy()),
        arg("join"),
        arg("--data"),
        arg(&dir.to_string_lossy()),
        escape(&log.to_string_lossy()),
        escape(&log.to_string_lossy()),
    )
}

/// Write the agent into `dir` and return what to tell the user to run.
pub(super) fn write_agent(dir: &Path, bundle: &Path) -> std::io::Result<String> {
    let path: PathBuf = dir.join(format!("{LABEL}.plist"));
    std::fs::write(&path, agent_text(&app::program(bundle), dir))?;
    let shown = path.display();
    Ok(format!(
        "to keep this computer connected after a reboot, run:\n  cp \"{shown}\" ~/Library/LaunchAgents/\n  launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/{LABEL}.plist\n\
         then allow AnyBot Hand under System Settings > Privacy & Security (Accessibility, Screen Recording, Automation) so Bots can use the screen"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-mach-23
    #[test]
    fn the_agent_starts_the_app_program_as_the_hand_of_this_folder_and_keeps_it_alive() {
        let text = agent_text(
            Path::new("/data/AnyBot Hand.app/Contents/MacOS/anybot"),
            Path::new("/Users/me/a&b"),
        );
        assert!(text.contains("<string>com.anybot.hand</string>"));
        assert!(text.contains(
            "<string>/data/AnyBot Hand.app/Contents/MacOS/anybot</string>\n\t\t<string>join</string>\n\t\t<string>--data</string>\n\t\t<string>/Users/me/a&amp;b</string>"
        ));
        assert!(text.contains("<key>RunAtLoad</key>\n\t<true/>"));
        assert!(text.contains("<key>KeepAlive</key>\n\t<true/>"));
        assert!(text.contains(
            "<key>StandardErrorPath</key>\n\t<string>/Users/me/a&amp;b/hand.log</string>"
        ));
    }

    #[test]
    fn writing_the_agent_stays_in_the_data_folder_and_names_the_two_commands() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/server-tests/agent");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let said = write_agent(&dir, &dir.join(app::APP)).unwrap();
        assert!(dir.join("com.anybot.hand.plist").is_file());
        assert!(said.contains("cp "), "{said}");
        assert!(said.contains("launchctl bootstrap gui/$(id -u)"), "{said}");
        assert!(said.contains("Accessibility"), "{said}");
    }
}
