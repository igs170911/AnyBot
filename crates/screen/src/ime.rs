//! The person's input method is put aside while text is typed key by key (12-12: on Ubuntu with 新酷音 on, every
//! letter went into 注音 and came out as other words: 「hi 您好我是a」 typed as 「您好我是，這是測信信ㄇ」, an e-mail
//! held 「÷塞」 at its end). The keys are sent as the letters they are, so the input method is switched to the plain
//! keyboard for the typing and back to the person's afterwards. Pasting needs none of this.

/// Runs a program of the desktop and gives what it printed, `None` when it could not be run.
pub(crate) type Run<'a> = &'a dyn Fn(&str, &[&str]) -> Option<String>;

/// A program of the desktop run as [`desktop`] runs it (a test gives its own).
pub type Runner = fn(&str, &[&str]) -> Option<String>;

/// What to switch back to after the typing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Restore {
    /// IBus had this engine on (`chewing`, `rime`…).
    Ibus(String),
    /// Fcitx 5 was taking keys.
    Fcitx,
}

/// The IBus engine that sends keys as they are.
const PLAIN: &str = "xkb:us::eng";

/// Whether IBus's `engine` turns keys into other text (every engine but a keyboard layout does).
fn composes(engine: &str) -> bool {
    !engine.is_empty() && !engine.starts_with("xkb:")
}

/// Switch the input method to plain keys, when one is on that composes; what to switch back to.
pub(crate) fn off(run: Run) -> Option<Restore> {
    if let Some(engine) = run("ibus", &["engine"]).map(|s| s.trim().to_owned())
        && composes(&engine)
    {
        // IBus says the switch failed when it cannot run setxkbmap on Wayland, but the engine is switched
        let _ = run("ibus", &["engine", PLAIN]);
        return Some(Restore::Ibus(engine));
    }
    // fcitx5-remote prints 2 while the input method takes keys, 1 while it is off
    if run("fcitx5-remote", &[]).is_some_and(|s| s.trim() == "2") {
        let _ = run("fcitx5-remote", &["-c"]);
        return Some(Restore::Fcitx);
    }
    None
}

/// Put the person's input method back.
pub(crate) fn back(run: Run, restore: Restore) {
    match restore {
        Restore::Ibus(engine) => {
            let _ = run("ibus", &["engine", &engine]);
        }
        Restore::Fcitx => {
            let _ = run("fcitx5-remote", &["-o"]);
        }
    }
}

/// How the desktop goes to its next input method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Next {
    /// It was told and has switched.
    Done,
    /// This combo switches it.
    Press(&'static str),
    /// There is none here to switch.
    None,
}

/// Go to the next input method of the desktop `run` runs programs on (`None`: a desktop that is not asked, such as a
/// Mac's). IBus is switched by its own keys, so that what the desktop's bar shows stays true.
pub(crate) fn next(run: Option<Runner>) -> Next {
    let Some(run) = run else {
        return Next::Press(if cfg!(target_os = "macos") {
            "ctrl+space"
        } else {
            "super+space"
        });
    };
    if run("fcitx5-remote", &[]).is_some_and(|s| matches!(s.trim(), "1" | "2")) {
        let _ = run("fcitx5-remote", &["-t"]);
        return Next::Done;
    }
    if run("ibus", &["engine"]).is_some_and(|s| !s.trim().is_empty()) {
        return Next::Press("super+space");
    }
    Next::None
}

/// Run `program` on this desktop, giving what it printed when it ran.
pub(crate) fn desktop(program: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests;
