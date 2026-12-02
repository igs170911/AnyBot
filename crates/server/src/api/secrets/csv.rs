//! A small CSV reader (RFC 4180: quotes, doubled quotes, line breaks inside quotes).

/// The records of `text`; a leading byte order mark is dropped and blank lines are skipped.
pub fn parse(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            ('"', true) => quoted = false,
            ('"', false) if field.is_empty() => quoted = true,
            (',', false) => row.push(std::mem::take(&mut field)),
            ('\r', false) => {}
            ('\n', false) => {
                row.push(std::mem::take(&mut field));
                if row.iter().any(|f| !f.is_empty()) {
                    rows.push(std::mem::take(&mut row));
                }
                row.clear();
            }
            (c, _) => field.push(c),
        }
    }
    row.push(field);
    if row.iter().any(|f| !f.is_empty()) {
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn quotes_commas_and_newlines() {
        let rows = parse("\u{feff}a,b\r\n\"x,1\",\"he said \"\"hi\"\"\"\n\n\"two\nlines\",z");
        assert_eq!(rows[0], ["a", "b"]);
        assert_eq!(rows[1], ["x,1", "he said \"hi\""]);
        assert_eq!(rows[2], ["two\nlines", "z"]);
        assert_eq!(rows.len(), 3);
    }
}
