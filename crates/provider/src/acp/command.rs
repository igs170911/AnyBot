//! Cutting a start command line into the program and its arguments.

/// Split on spaces, keeping `'...'` and `"..."` together; a backslash makes
/// the next character plain. Returns an empty list for a blank line.
pub(super) fn split(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (None, '\'' | '"') => {
                quote = Some(c);
                started = true;
            }
            (Some(q), _) if c == q => quote = None,
            (_, '\\') => {
                if let Some(next) = chars.next() {
                    cur.push(next);
                    started = true;
                }
            }
            (None, c) if c.is_whitespace() => {
                if started {
                    out.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            (_, c) => {
                cur.push(c);
                started = true;
            }
        }
    }
    if started {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn splits_like_a_shell_would_for_simple_lines() {
        assert_eq!(split("gemini --acp"), ["gemini", "--acp"]);
        assert_eq!(split("npx -y @a/b@1.0.0"), ["npx", "-y", "@a/b@1.0.0"]);
        assert_eq!(
            split(r#"  run "a b" 'c d' e\ f "#),
            ["run", "a b", "c d", "e f"]
        );
        assert!(split("   ").is_empty());
        assert_eq!(split("x ''"), ["x", ""]);
    }
}
