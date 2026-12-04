//! Fixing an answer while it streams (FR-rule-6): text is held back for a few characters, and a
//! word that is not finished, so a word is whole when it is changed; code is passed through.

use super::{Ctx, TextRule, apply};

/// How many characters are held back when a run of Chinese goes on without a break.
const HOLD: usize = 8;

/// How long such a run may get before it is shown anyway.
const RUN: usize = 40;

/// Fixes pieces of an answer as they arrive.
#[derive(Debug)]
pub struct Stream {
    rules: Vec<TextRule>,
    user: String,
    pending: String,
    fenced: bool,
    /// Part of the current line was shown already.
    mid: bool,
}

impl Stream {
    /// A stream that runs the `fix` rules of the reply moment; `user` is the user's message.
    pub fn new(rules: &[TextRule], user: &str) -> Self {
        Self {
            rules: rules
                .iter()
                .filter(|r| r.phase == "reply" && r.how == "fix")
                .cloned()
                .collect(),
            user: user.to_owned(),
            pending: String::new(),
            fenced: false,
            mid: false,
        }
    }

    fn fix(&self, text: &str) -> String {
        let ctx = Ctx {
            user: &self.user,
            unverified: false,
        };
        apply(&self.rules, "reply", text, &ctx).text
    }

    /// The part of the arrived text that may be shown now (fixed); the rest waits.
    pub fn feed(&mut self, more: &str) -> String {
        self.pending.push_str(more);
        let mut out = String::new();
        while let Some(i) = self.pending.find('\n') {
            let line: String = self.pending.drain(..=i).collect();
            out.push_str(&self.line(&line));
        }
        let first = self.pending.trim_start().chars().next();
        if self.fenced && (self.mid || first != Some('`')) {
            self.mid |= !self.pending.is_empty();
            out.push_str(&std::mem::take(&mut self.pending));
        } else if !self.fenced {
            let part = self.safe_part();
            self.mid |= !part.is_empty();
            out.push_str(&part);
        }
        out
    }

    /// Whatever is held when the answer ends.
    pub fn finish(&mut self) -> String {
        let rest = std::mem::take(&mut self.pending);
        if self.fenced { rest } else { self.fix(&rest) }
    }

    fn line(&mut self, line: &str) -> String {
        let fence = !self.mid && line.trim_start().starts_with("```");
        self.mid = false;
        let shown = if self.fenced || fence {
            line.to_owned()
        } else {
            self.fix(line)
        };
        if fence {
            self.fenced = !self.fenced;
        }
        shown
    }

    /// The front of the unfinished line that cannot change when more arrives: up to the last
    /// character that is not a Chinese character (a word does not reach across it), and never
    /// into the last word, an open inline code or a long run without a break.
    fn safe_part(&mut self) -> String {
        let chars: Vec<(usize, char)> = self.pending.char_indices().collect();
        let broke = chars
            .iter()
            .rposition(|(_, c)| !is_han(*c))
            .map_or(0, |i| i + 1);
        let long = chars.len().saturating_sub(HOLD);
        let mut cut = if chars.len() - broke > RUN {
            long
        } else {
            broke
        };
        let token = chars
            .iter()
            .rposition(|(_, c)| c.is_whitespace())
            .map_or(0, |i| i + 1);
        cut = cut.min(token);
        let at = |n: usize| chars.get(n).map_or(self.pending.len(), |c| c.0);
        if self.pending[..at(cut)].matches('`').count() % 2 == 1 {
            cut = chars[..cut]
                .iter()
                .rposition(|(_, c)| *c == '`')
                .unwrap_or(0);
        }
        let head: String = self.pending.drain(..at(cut)).collect();
        self.fix(&head)
    }
}

fn is_han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{2FA1F}')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Vec<TextRule> {
        vec![TextRule {
            id: 1,
            phase: "reply".into(),
            cond: "simplified".into(),
            param: "*".into(),
            how: "fix".into(),
            replace: String::new(),
            note: String::new(),
        }]
    }

    fn run(pieces: &[&str]) -> String {
        let mut s = Stream::new(&rules(), "");
        let mut out = String::new();
        for p in pieces {
            out.push_str(&s.feed(p));
        }
        out.push_str(&s.finish());
        out
    }

    #[test]
    fn streamed_text_comes_out_fixed_and_whole() {
        // FR-rule-6
        let whole = "这是软件，文件在 /home/用户/a.txt 里。\n```\n这是代码\n```\n结束了";
        let one = run(&[whole]);
        assert_eq!(
            one,
            "這是軟體，檔案在 /home/用户/a.txt 裡。\n```\n这是代码\n```\n結束了"
        );
        let chars: Vec<String> = whole.chars().map(String::from).collect();
        let refs: Vec<&str> = chars.iter().map(String::as_str).collect();
        assert_eq!(run(&refs), one, "the same however the text is cut");
    }

    #[test]
    fn inline_code_split_across_pieces_is_kept() {
        assert_eq!(run(&["看 `这", "个` 吧"]), "看 `这个` 吧");
    }
}
