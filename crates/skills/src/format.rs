//! The SKILL.md front matter (FR-skill-1): `name`, `description`,
//! `argument-hint`, `allowed-tools`, `arguments`, `invoke`. Anything else, `steps` too,
//! is ignored (FR-skill-23).

use crate::error::{Error, Result};

/// Longest name and description.
const MAX_NAME: usize = 64;
const MAX_DESCRIPTION: usize = 1024;

/// What a SKILL.md says about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meta {
    /// The name the model and the user call it by.
    pub name: String,
    /// One line for the prompt.
    pub description: String,
    /// What to type after `/name`, e.g. `[file] [format]`.
    pub argument_hint: String,
    /// The tools it says it uses; shown, never enforced (FR-skill-17).
    pub allowed_tools: Vec<String>,
    /// Names of the arguments in order, for `$name`.
    pub arguments: Vec<String>,
    /// `invoke: manual` (or `disable-model-invocation: true`): only used when the person types
    /// `/name`; the Bot never picks it by itself.
    pub manual: bool,
    /// `invoke: background` (or `user-invocable: false`): intended for automatic Bot selection in
    /// the background, hidden from the chat `/` menu by default.
    pub background: bool,
}

/// The front matter and the text after it. Text without front matter has an
/// empty [`Meta`] and is all body.
pub fn split(md: &str) -> (Meta, &str) {
    let text = md.strip_prefix('\u{feff}').unwrap_or(md);
    let Some(rest) = text.strip_prefix("---") else {
        return (Meta::default(), text);
    };
    let Some(rest) = rest
        .strip_prefix('\n')
        .or_else(|| rest.strip_prefix("\r\n"))
    else {
        return (Meta::default(), text);
    };
    let mut head_len = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            let body = &rest[head_len + line.len()..];
            return (parse_head(&rest[..head_len]), body);
        }
        head_len += line.len();
    }
    (Meta::default(), text)
}

/// The meta of a SKILL.md that must be valid: a name and a description.
pub fn parse(md: &str) -> Result<Meta> {
    let (meta, _) = split(md);
    let name = meta.name.trim();
    let bad = |what: &str| Error::bad("skill_bad_front", &[("field", what)]);
    if name.is_empty() || name.chars().count() > MAX_NAME || name.contains(['\n', '/']) {
        return Err(bad("name"));
    }
    let d = meta.description.trim();
    if d.is_empty() || d.chars().count() > MAX_DESCRIPTION {
        return Err(bad("description"));
    }
    Ok(Meta {
        name: name.to_owned(),
        description: d.to_owned(),
        ..meta
    })
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    for q in ['"', '\''] {
        if let Some(inner) = v.strip_prefix(q).and_then(|r| r.strip_suffix(q)) {
            return inner.to_owned();
        }
    }
    v.to_owned()
}

fn list_of(v: &str) -> Vec<String> {
    let v = v.trim().trim_start_matches('[').trim_end_matches(']');
    let sep = if v.contains(',') { ',' } else { ' ' };
    v.split(sep)
        .map(|s| unquote(s.trim()))
        .filter(|s| !s.is_empty())
        .collect()
}

/// The value of one key: its own line, plus the indented lines of a block
/// (`>`, `|`) or of a `- item` list.
fn value_of(first: &str, more: &[&str]) -> (String, bool) {
    let f = first.trim();
    if f.starts_with(['>', '|']) {
        let fold = f.starts_with('>');
        let lines: Vec<&str> = more.iter().map(|l| l.trim()).collect();
        let sep = if fold { " " } else { "\n" };
        return (lines.join(sep).trim().to_owned(), false);
    }
    if f.is_empty() {
        let items: Vec<String> = more
            .iter()
            .filter_map(|l| l.trim().strip_prefix("- "))
            .map(unquote)
            .collect();
        if !items.is_empty() {
            return (items.join(","), true);
        }
    }
    (unquote(f), f.starts_with('['))
}

fn parse_head(head: &str) -> Meta {
    let lines: Vec<&str> = head.lines().collect();
    let mut meta = Meta::default();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        i += 1;
        let top = !line.starts_with([' ', '\t']);
        let Some((key, first)) = line.split_once(':').filter(|_| top) else {
            continue;
        };
        let start = i;
        while i < lines.len() && (lines[i].starts_with([' ', '\t']) || lines[i].trim().is_empty()) {
            i += 1;
        }
        let (value, _) = value_of(first, &lines[start..i]);
        match key.trim() {
            "name" => meta.name = value,
            "description" => meta.description = value,
            "argument-hint" => meta.argument_hint = value,
            "allowed-tools" => meta.allowed_tools = list_of(&value),
            "arguments" => meta.arguments = list_of(&value),
            "invoke" => {
                if value.eq_ignore_ascii_case("manual") {
                    meta.manual = true;
                } else if value.eq_ignore_ascii_case("background") {
                    meta.background = true;
                }
            }
            "disable-model-invocation" if value.eq_ignore_ascii_case("true") => {
                meta.manual = true;
            }
            "user-invocable" if value.eq_ignore_ascii_case("false") => {
                meta.background = true;
            }
            _ => {}
        }
    }
    if meta.arguments.is_empty() {
        meta.arguments = hint_names(&meta.argument_hint);
    }
    meta
}

/// `[file] [format]` or `<file> <format>` as names.
fn hint_names(hint: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur: Option<String> = None;
    for c in hint.chars() {
        match (c, cur.as_mut()) {
            ('[' | '<', None) => cur = Some(String::new()),
            (']' | '>', Some(_)) => out.extend(cur.take().filter(|n| is_name(n))),
            (_, Some(n)) => n.push(c),
            _ => {}
        }
    }
    out
}

fn is_name(n: &str) -> bool {
    !n.is_empty()
        && n.chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_plain_folded_and_list_values() {
        let md = "---\nname: xlsx\ndescription: >-\n  做試算表\n  和 CSV\nargument-hint: \"[file] [format]\"\n\
allowed-tools:\n  - read_file\n  - shell\nsteps:\n  - a: b\n---\n# Body\n";
        let (m, body) = split(md);
        assert_eq!(m.name, "xlsx");
        assert_eq!(m.description, "做試算表 和 CSV");
        assert_eq!(m.argument_hint, "[file] [format]");
        assert_eq!(m.allowed_tools, ["read_file", "shell"]);
        assert_eq!(m.arguments, ["file", "format"]);
        assert_eq!(body, "# Body\n");
    }

    #[test]
    fn allowed_tools_may_be_a_line_and_arguments_may_be_named() {
        let md =
            "---\nname: a\ndescription: d\nallowed-tools: Read, Bash\narguments: [x, y]\n---\n";
        let m = parse(md).unwrap();
        assert_eq!(m.allowed_tools, ["Read", "Bash"]);
        assert_eq!(m.arguments, ["x", "y"]);
    }

    // INV-evo-4
    #[test]
    fn invoke_manual_and_background_and_claude_frontmatter_flags_are_read() {
        let md = |v: &str| format!("---\nname: a\ndescription: d\n{v}---\n");
        let m = parse(&md("invoke: manual\n")).unwrap();
        assert!((m.manual, m.background) == (true, false));
        assert!(parse(&md("invoke: \"Manual\"\n")).unwrap().manual);
        assert!(
            parse(&md("disable-model-invocation: true\n"))
                .unwrap()
                .manual
        );
        let bg = parse(&md("invoke: background\n")).unwrap();
        assert!((bg.manual, bg.background) == (false, true));
        assert!(parse(&md("user-invocable: false\n")).unwrap().background);
        let def = parse(&md("invoke: auto\n")).unwrap();
        assert!((def.manual, def.background) == (false, false));
        let empty = parse(&md("")).unwrap();
        assert!((empty.manual, empty.background) == (false, false));
    }

    // FR-skill-1
    #[test]
    fn a_skill_needs_a_name_and_a_description() {
        assert!(parse("# no front matter").is_err());
        assert!(parse("---\nname: a\n---\n").is_err());
        assert!(parse("---\ndescription: d\n---\n").is_err());
        assert!(parse("---\nname: a/b\ndescription: d\n---\n").is_err());
        assert!(parse("---\nname: a\ndescription: d\n---\n").is_ok());
    }

    // FR-skill-23
    #[test]
    fn a_steps_block_is_ignored() {
        let md = "---\nname: a\ndescription: d\nsteps:\n  - tool: shell\n    name: nope\n---\nx";
        assert_eq!(parse(md).unwrap().name, "a");
    }
}
