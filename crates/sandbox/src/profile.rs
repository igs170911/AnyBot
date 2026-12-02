//! The macOS profile for `sandbox-exec -p`, made from the same patterns.
//! macOS can say "deny", so the profile allows everything and denies the paths.

/// One pattern as a profile filter: `(subpath …)` for a path or `dir/**`, a
/// regular expression for the rest. A match also covers everything under it.
fn filter(pattern: &str) -> String {
    let literal = pattern.strip_suffix("/**").unwrap_or(pattern);
    if !literal.contains(['*', '?']) {
        return format!("(subpath \"{}\")", escape(literal));
    }
    let mut re = String::from("^");
    let mut it = pattern.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '*' if it.peek() == Some(&'*') => {
                it.next();
                if it.peek() == Some(&'/') {
                    it.next();
                    re.push_str("(.*/)?");
                } else {
                    re.push_str(".*");
                }
            }
            '*' => re.push_str("[^/]*"),
            '?' => re.push_str("[^/]"),
            c if c.is_ascii_alphanumeric() || c == '/' => re.push(c),
            c => {
                re.push('\\');
                re.push(c);
            }
        }
    }
    re.push_str("(/.*)?$");
    format!("(regex #\"{}\")", re.replace('"', "\\\""))
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// The whole profile.
pub fn profile(deny_read: &[String], deny_write: &[String]) -> String {
    let mut out = String::from("(version 1)\n(allow default)\n");
    for (op, list) in [("file-read*", deny_read), ("file-write*", deny_write)] {
        if list.is_empty() {
            continue;
        }
        out.push_str(&format!("(deny {op}\n"));
        for p in list {
            out.push_str(&format!("  {}\n", filter(p)));
        }
        out.push_str(")\n");
    }
    out
}
