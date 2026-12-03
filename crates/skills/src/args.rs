//! Putting what the user typed into a skill's text (FR-skill-15):
//! `$ARGUMENTS`, `$0`, `$1`, and `$name`; when the text names none of them,
//! the arguments are added at the end.

use crate::words;

/// Split `args` into words the way a shell would: spaces separate, quotes group.
pub fn words_of(args: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut any = false;
    for c in args.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => {
                quote = Some(c);
                any = true;
            }
            (None, c) if c.is_whitespace() => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            (_, c) => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// `text` with the arguments filled in. `names` are the skill's named arguments in order.
pub fn substitute(text: &str, args: &str, names: &[String]) -> String {
    let args = args.trim();
    if args.is_empty() {
        return text.to_owned();
    }
    let given = words_of(args);
    let mut out = String::with_capacity(text.len() + args.len());
    let mut used = false;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$'
            && let Some((value, len)) = placeholder(&chars[i + 1..], args, &given, names)
        {
            out.push_str(&value);
            used = true;
            i += 1 + len;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    if !used {
        out.push_str(&words::appended_arguments(args));
    }
    out
}

/// The value of the placeholder at the start of `rest` and how many characters it covers.
fn placeholder(
    rest: &[char],
    args: &str,
    given: &[String],
    names: &[String],
) -> Option<(String, usize)> {
    let word: String = rest
        .iter()
        .take_while(|c| c.is_alphanumeric() || **c == '_' || **c == '-')
        .collect();
    if word.is_empty() {
        return None;
    }
    let len = word.chars().count();
    if word == "ARGUMENTS" {
        return Some((args.to_owned(), len));
    }
    if let Ok(n) = word.parse::<usize>() {
        return Some((given.get(n).cloned().unwrap_or_default(), len));
    }
    // the longest name that fits, so `$file2` is not `$file` and a 2
    let at = names
        .iter()
        .enumerate()
        .filter(|(_, n)| word.starts_with(n.as_str()) && !n.is_empty())
        .max_by_key(|(_, n)| n.len())?;
    let (pos, name) = at;
    Some((
        given.get(pos).cloned().unwrap_or_default(),
        name.chars().count(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(n: &[&str]) -> Vec<String> {
        n.iter().map(|s| (*s).to_owned()).collect()
    }

    // FR-skill-15
    #[test]
    fn the_four_ways_to_write_an_argument() {
        assert_eq!(substitute("do $ARGUMENTS now", "a b", &[]), "do a b now");
        assert_eq!(
            substitute("first $0 then $1", "a \"b c\"", &[]),
            "first a then b c"
        );
        assert_eq!(
            substitute("from $src to $dst", "x.csv y.xlsx", &names(&["src", "dst"])),
            "from x.csv to y.xlsx"
        );
        assert_eq!(substitute("$ARGUMENTS", "", &[]), "$ARGUMENTS");
    }

    // FR-skill-15
    #[test]
    fn arguments_nobody_placed_go_at_the_end() {
        let out = substitute("no placeholders", "hello", &[]);
        assert!(out.starts_with("no placeholders"));
        assert!(out.ends_with("hello"), "{out}");
        assert_eq!(substitute("same", "", &[]), "same");
    }

    #[test]
    fn a_missing_argument_is_empty_and_a_price_is_not_a_placeholder() {
        assert_eq!(substitute("[$1]", "only", &[]), "[]");
        assert_eq!(
            substitute("cost $ 5 and $", "x", &[]),
            "cost $ 5 and $\n\n參數：x"
        );
    }
}
