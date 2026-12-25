//! What a call of one step works on, and so how it waits for the others (S-4).
//! Calls that touch nothing run side by side. Calls that name the same file on
//! the same machine wait for each other. A call whose footprint cannot be told
//! (a command, a write with no path) runs alone, and so does a tool that works
//! one shared thing, in the order asked.

use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use super::Turn;
use super::exec::Ready;

/// A thing a call works on; calls on the same one never overlap.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(super) enum Resource {
    /// A file as the file tools see it (`None`: this computer).
    Path { machine: Option<i64>, path: PathBuf },
    /// A tool that works one shared thing.
    Tool(String),
}

/// How a call holds the step: beside the others, or alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Hold {
    Shared,
    Exclusive,
}

#[derive(Debug)]
pub(super) struct Footprint {
    pub hold: Hold,
    pub resource: Option<Resource>,
}

/// The footprint of a call the gate let through.
pub(super) fn of(ready: &Ready) -> Footprint {
    let kind = ready.tool.kind();
    let unknown =
        kind == Some("run") || (ready.resource.is_none() && matches!(kind, Some("write" | "send")));
    let hold = if unknown {
        Hold::Exclusive
    } else {
        Hold::Shared
    };
    let resource = if ready.tool.one_at_a_time() {
        Some(Resource::Tool(ready.tool.name().to_owned()))
    } else {
        ready.resource.clone()
    };
    Footprint { hold, resource }
}

impl Turn<'_> {
    /// The file a call names, as the gate and the file tools see it. On
    /// another machine the written path is kept, since only that machine can
    /// resolve it.
    pub(super) async fn resource_of(&self, args: &Value) -> Option<Resource> {
        let raw = args.get("path")?.as_str()?.trim();
        if raw.is_empty() {
            return None;
        }
        let machine = super::place::hand_of(args);
        let path = match machine {
            None => match std::env::home_dir() {
                Some(home) => {
                    let work = anybot_tools::paths::work_dir(
                        self.agent.db(),
                        self.who,
                        Some(self.thread.id),
                        &home,
                    )
                    .await;
                    anybot_tools::paths::real_path(raw, &home, &work)
                }
                None => lexical(raw),
            },
            Some(_) => lexical(raw),
        };
        Some(Resource::Path { machine, path })
    }
}

/// Removes `.`, empty parts and `..` that can be removed, without touching the disk.
fn lexical(raw: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for part in Path::new(raw.trim()).components() {
        match part {
            Component::ParentDir => match out.components().next_back() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                Some(Component::RootDir) => {}
                _ => out.push(".."),
            },
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use proptest::prelude::*;

    use super::{Resource, lexical};

    #[test]
    fn spellings_of_one_path_are_one_path() {
        assert_eq!(lexical("./f.txt"), PathBuf::from("f.txt"));
        assert_eq!(lexical("f.txt"), PathBuf::from("f.txt"));
        assert_eq!(lexical("a//b/./c/"), PathBuf::from("a/b/c"));
        assert_eq!(lexical("a/../f.txt"), PathBuf::from("f.txt"));
        assert_eq!(lexical("../f.txt"), PathBuf::from("../f.txt"));
        assert_eq!(lexical("../../x"), PathBuf::from("../../x"));
        assert_eq!(lexical("/../x"), PathBuf::from("/x"));
    }

    // INV-tool-2
    #[test]
    fn the_same_name_on_two_machines_is_two_resources() {
        let here = Resource::Path {
            machine: None,
            path: PathBuf::from("/h/f.txt"),
        };
        let there = Resource::Path {
            machine: Some(2),
            path: PathBuf::from("f.txt"),
        };
        assert_ne!(here, there);
    }

    proptest! {
        // INV-tool-2
        #[test]
        fn a_path_has_no_dot_parts_and_normalizing_twice_changes_nothing(raw in "[a-z./]{0,20}") {
            let once = lexical(&raw);
            prop_assert!(once.components().all(|c| !matches!(c, std::path::Component::CurDir)));
            prop_assert_eq!(lexical(&once.to_string_lossy()), once);
        }
    }
}
