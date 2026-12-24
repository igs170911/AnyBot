//! Programs AnyBot starts that must end together with everything they started.

use tokio::process::Command;

/// Let `cmd` lead a group of its own, so that ending the group reaches all it starts (Windows has no such
/// groups: there the whole tree below the program is ended instead, and it gets no window).
pub fn own(cmd: &mut Command) -> &mut Command {
    #[cfg(unix)]
    let cmd = cmd.process_group(0);
    #[cfg(windows)]
    let cmd = {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW)
    };
    cmd
}
