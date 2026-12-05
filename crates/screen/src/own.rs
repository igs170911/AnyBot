//! AnyBot's own windows are never pressed into (#538, as the old version's gate did): the window of AnyBot's server or
//! of what runs it (its terminal, tmux…), whose keys would stop it, and a browser showing AnyBot's own page, whose
//! buttons answer the Bot's own questions.

use crate::backend::App;

/// `pid` and the processes it runs under, up to the first one there is no parent of; `parent` says a process's parent.
pub(crate) fn lineage(pid: u32, parent: impl Fn(u32) -> Option<u32>) -> Vec<u32> {
    let mut out = vec![pid];
    let mut at = pid;
    while let Some(p) = parent(at).filter(|p| *p > 1 && !out.contains(p)) {
        out.push(p);
        at = p;
    }
    out
}

/// A process's parent, from `/proc` (Linux); `None` elsewhere or when it is gone.
pub(crate) fn parent_of(pid: u32) -> Option<u32> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // the name in parentheses can hold spaces: the fields after its last `)` are state, then the parent
    let rest = stat.rsplit_once(')')?.1;
    rest.split_whitespace().nth(1)?.parse().ok()
}

/// This program and what runs it.
pub(crate) fn ours() -> Vec<u32> {
    lineage(std::process::id(), parent_of)
}

/// Whether a window titled so shows AnyBot's own page (its title is `AnyBot`, or `AnyBot - …`).
pub(crate) fn anybot_page(front: &App) -> bool {
    front.title.split(" - ").any(|part| part.trim() == "AnyBot")
}

#[cfg(test)]
mod tests {
    use super::*;

    // FR-scr-10
    #[test]
    fn our_lineage_is_this_process_and_every_one_above_it_but_init() {
        // anybot 40 runs in a shell 30 in tmux 20 under init 1
        let tree = |p: u32| match p {
            40 => Some(30),
            30 => Some(20),
            20 => Some(1),
            _ => None,
        };
        assert_eq!(lineage(40, tree), [40, 30, 20]);
        // a loop in a broken table ends
        assert_eq!(lineage(5, |p| Some(if p == 5 { 6 } else { 5 })), [5, 6]);
        let me = ours();
        assert_eq!(me[0], std::process::id());
        assert_eq!(parent_of(u32::MAX), None);
    }

    // FR-scr-10
    #[test]
    fn anybots_own_page_is_told_by_its_title() {
        let page = |t: &str| App {
            program: "chromium".into(),
            title: t.into(),
        };
        assert!(anybot_page(&page("AnyBot - Chromium")));
        assert!(anybot_page(&page("AnyBot - 設定")));
        assert!(anybot_page(&page("AnyBot")));
        assert!(!anybot_page(&page("AnyBot evaluation - Chromium")));
        assert!(!anybot_page(&page("Home Page - Chromium")));
    }
}
