//! The systemd user service that keeps a hand running on a Linux machine with no desktop (FR-mach-23).
//!
//! `anybot join` only writes the unit file, into the hand's own data folder,
//! and says which two commands switch it on; it never runs `systemctl` itself.

use std::path::Path;

/// The unit file's name.
pub(super) const UNIT: &str = "anybot-hand.service";

/// `text` as one systemd word: quoted, with `\` and `"` escaped.
fn word(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The unit that starts `exe` as the hand of `dir`, again after it dies and at boot.
pub(super) fn unit_text(exe: &Path, dir: &Path, host_name: &str) -> String {
    let host: String = host_name.chars().filter(|c| !c.is_control()).collect();
    format!(
        "[Unit]\n\
         Description=AnyBot hand of {host}\n\
         After=network-online.target\n\
         Wants=network-online.target\n\
         \n\
         [Service]\n\
         ExecStart={} join --data {}\n\
         Restart=always\n\
         RestartSec=5\n\
         \n\
         [Install]\n\
         WantedBy=default.target\n",
        word(&exe.to_string_lossy()),
        word(&dir.to_string_lossy()),
    )
}

/// Write the unit into `dir` and return what to tell the user to run.
pub(super) fn write_unit(dir: &Path, exe: &Path, host_name: &str) -> std::io::Result<String> {
    let path = dir.join(UNIT);
    std::fs::write(&path, unit_text(exe, dir, host_name))?;
    let shown = path.display();
    Ok(format!(
        "to keep this computer connected after a reboot, run:\n  systemctl --user enable --now {shown}\n  loginctl enable-linger \"$USER\""
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-mach-23
    #[test]
    fn the_unit_starts_this_program_as_the_hand_of_this_folder_and_restarts_it() {
        let text = unit_text(
            Path::new("/opt/any bot/anybot"),
            Path::new("/home/me/.local/share/anybot-hand"),
            "Studio\n",
        );
        assert!(text.contains(
            "ExecStart=\"/opt/any bot/anybot\" join --data \"/home/me/.local/share/anybot-hand\"\n"
        ));
        assert!(text.contains("Restart=always"));
        assert!(text.contains("WantedBy=default.target"));
        assert!(text.contains("Description=AnyBot hand of Studio\n"));
        assert_eq!(word("a\"b\\c"), "\"a\\\"b\\\\c\"");
    }

    #[test]
    fn writing_the_unit_stays_in_the_data_folder_and_names_the_commands() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/server-tests/unit");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let said = write_unit(&dir, Path::new("/x/anybot"), "h").unwrap();
        assert!(dir.join(UNIT).is_file());
        assert!(said.contains("systemctl --user enable --now"));
        assert!(said.contains(UNIT));
    }
}
