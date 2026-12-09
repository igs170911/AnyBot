//! The name a Bot calls an MCP tool by: `mcp__<server>__<tool>`, only `[a-zA-Z0-9_-]`, at most 64 characters.

/// Longest tool name the model services accept.
const MAX: usize = 64;
/// Longest server part kept.
const MAX_SERVER: usize = 40;

fn clean(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// The server's part: cleaned, and with no `__` in it, so the gate can tell where the tool begins.
fn server_part(server: &str) -> String {
    let mut out = String::new();
    for c in clean(server).chars() {
        if c == '_' && out.ends_with('_') {
            continue;
        }
        out.push(c);
    }
    out.chars().take(MAX_SERVER).collect()
}

/// FNV-1a: a short stable tag, so names that had to be changed stay apart and never change between runs.
fn tag(text: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for b in text.bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("{h:08x}")
}

/// The name of `tool` of `server`. A tool whose name is already fine and short enough keeps it;
/// any other gets the cleaned or cut name plus a tag made from the original, so it is the same every time.
pub fn tool_name(server: &str, tool: &str) -> String {
    let s = server_part(server);
    let t = clean(tool);
    let plain = format!("mcp__{s}__{t}");
    if t == tool && plain.len() <= MAX {
        return plain;
    }
    let tag = tag(&format!("{server}\0{tool}"));
    let room = MAX.saturating_sub("mcp__".len() + s.len() + "__".len() + 1 + tag.len());
    let cut: String = t.chars().take(room).collect();
    format!("mcp__{s}__{cut}_{tag}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fine_name_is_kept() {
        assert_eq!(tool_name("fake", "echo"), "mcp__fake__echo");
        assert_eq!(tool_name("my-notes", "add_note"), "mcp__my-notes__add_note");
    }

    #[test]
    fn odd_characters_are_replaced_and_the_name_stays_apart_from_look_alikes() {
        let a = tool_name("fake", "a.b");
        let b = tool_name("fake", "a_b");
        assert!(a.starts_with("mcp__fake__a_b_"), "{a}");
        assert_eq!(b, "mcp__fake__a_b");
        assert_ne!(a, b);
        assert_eq!(a, tool_name("fake", "a.b"));
        assert!(
            a.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        );
    }

    #[test]
    fn the_server_part_never_holds_two_underscores_in_a_row() {
        assert_eq!(tool_name("a__b", "t"), "mcp__a_b__t");
        assert_eq!(tool_name("mcp", "t"), "mcp__mcp__t");
    }

    #[test]
    fn a_long_name_is_cut_to_64_and_stays_different_when_only_the_end_differs() {
        let long = "x".repeat(100);
        let a = tool_name("srv", &format!("{long}1"));
        let b = tool_name("srv", &format!("{long}2"));
        assert!(a.len() <= 64 && b.len() <= 64, "{a}");
        assert_ne!(a, b);
    }
}
