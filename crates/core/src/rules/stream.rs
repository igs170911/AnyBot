//! Fixing an answer while it streams (FR-rule-6): text is held back for a few characters, and a
//! word that is not finished, so a word is whole when it is changed; code is passed through.

use super::{Ctx, TextRule, apply};

/// How many characters are held back at the end of what has arrived (none: the final text is put right when the answer is settled).
const HOLD: usize = 0;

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
        if self.rules.is_empty() {
            return more.to_owned();
        }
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

    /// The front of the unfinished line that is safe to show: all of it
    /// (a word that is not finished), and not into the last word when that may be an address or
    /// a path, nor into an open inline code. A Chinese word cut here is put right when the whole
    /// answer is settled.
    fn safe_part(&mut self) -> String {
        let chars: Vec<(usize, char)> = self.pending.char_indices().collect();
        let mut cut = chars.len().saturating_sub(HOLD);
        let word_at = chars
            .iter()
            .rposition(|(_, c)| c.is_whitespace())
            .map_or(0, |i| i + 1);
        let at = |n: usize| chars.get(n).map_or(self.pending.len(), |c| c.0);
        let word = &self.pending[at(word_at)..];
        let risky = word.starts_with(['/', '~', '.'])
            || "https://".starts_with(word)
            || word.starts_with("http");
        if risky {
            cut = cut.min(word_at);
        }
        if self.pending[..at(cut)].matches('`').count() % 2 == 1 {
            cut = chars[..cut]
                .iter()
                .rposition(|(_, c)| *c == '`')
                .unwrap_or(0);
        }
        // a line that may be a code fence is shown whole, once it is complete
        let lead = self.pending.trim_start();
        if !self.mid && lead.starts_with('`') && (lead.len() < 3 || lead.starts_with("```")) {
            cut = 0;
        }
        let head: String = self.pending.drain(..at(cut)).collect();
        self.fix(&head)
    }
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
        let whole = "这是说明，在 /home/用户/a.txt 里。\n```\n这是代码\n```\n结束了";
        let one = run(&[whole]);
        assert_eq!(
            one,
            "這是說明，在 /home/用户/a.txt 裡。\n```\n这是代码\n```\n結束了"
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
