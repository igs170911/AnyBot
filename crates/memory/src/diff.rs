//! The difference between two versions of a note, line by line (FR-mem-3).

use similar::{ChangeTag, TextDiff};

/// One line of a difference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// `=` kept, `+` added, `-` taken out.
    pub op: char,
    /// The line, without its newline.
    pub text: String,
}

/// How `new` differs from `old`, line by line.
pub fn lines(old: &str, new: &str) -> Vec<Line> {
    TextDiff::from_lines(old, new)
        .iter_all_changes()
        .map(|c| Line {
            op: match c.tag() {
                ChangeTag::Equal => '=',
                ChangeTag::Insert => '+',
                ChangeTag::Delete => '-',
            },
            text: c.value().trim_end_matches('\n').to_owned(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edited_line_is_one_out_and_one_in() {
        // FR-mem-3
        let d = lines("名字\n電話 0988\n", "名字\n電話 0912\n");
        let ops: String = d.iter().map(|l| l.op).collect();
        assert_eq!(ops, "=-+");
        assert_eq!(d[2].text, "電話 0912");
        assert!(lines("a", "a").iter().all(|l| l.op == '='));
    }
}
