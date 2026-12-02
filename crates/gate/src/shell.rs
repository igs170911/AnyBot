//! Taking a command line apart before it is matched (FR-gate-8, 9, 11):
//! pipes, `&&`, `;`, `$( )` and backticks become separate segments; quotes,
//! escapes, full-width letters and odd spaces are folded away; anything that
//! cannot be followed is reported as unreadable, and the gate asks.

/// One simple command: its words, with quotes and escapes removed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Segment {
    /// Program first, then its arguments.
    pub words: Vec<String>,
    /// Files it writes with `>` or `>>`.
    pub writes: Vec<String>,
    /// Its input comes from a pipe.
    pub piped: bool,
}

/// A command line taken apart.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Parsed {
    /// Every simple command in it, nested ones included.
    pub segments: Vec<Segment>,
    /// Why it cannot be followed, as a code the web translates.
    pub unreadable: Option<&'static str>,
}

/// Programs that run text they are given, so what they run cannot be seen.
const OPAQUE: &[&str] = &[
    "eval", "exec", "source", ".", "xargs", "timeout", "watch", "bash", "sh", "zsh", "dash", "ksh",
    "fish", "csh", "tcsh",
];

/// Programs that run code given with one of these flags.
const INLINE: &[(&str, &[&str])] = &[
    ("python", &["-c"]),
    ("python3", &["-c"]),
    ("node", &["-e", "--eval", "-p"]),
    ("perl", &["-e", "-E"]),
    ("ruby", &["-e"]),
    ("php", &["-r"]),
    ("lua", &["-e"]),
    ("find", &["-exec", "-execdir", "-ok", "-okdir", "-delete"]),
];

/// Wrappers that only run what follows them.
const WRAPPERS: &[&str] = &[
    "time", "nohup", "command", "builtin", "nice", "env", "stdbuf",
];

/// Fold look-alike characters: full-width ASCII, ideographic space, dash
/// variants; drop zero-width characters.
pub(super) fn fold(text: &str) -> String {
    text.chars()
        .filter_map(|c| match c {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0),
            '\u{3000}' | '\u{00A0}' => Some(' '),
            '\u{2010}'..='\u{2015}' | '\u{2212}' => Some('-'),
            '\u{200B}'..='\u{200D}' | '\u{FEFF}' | '\u{2060}' => None,
            other => Some(other),
        })
        .collect()
}

struct Scan {
    chars: Vec<char>,
    i: usize,
    word: String,
    in_word: bool,
    cur: Segment,
    out: Vec<Segment>,
    bad: Option<&'static str>,
    /// The next word is a file being written.
    write_next: bool,
    next_piped: bool,
}

/// Take `line` apart.
pub(super) fn parse(line: &str) -> Parsed {
    let mut s = Scan::new(&fold(line));
    s.run();
    s.finish()
}

impl Scan {
    fn new(line: &str) -> Self {
        Self {
            chars: line.chars().collect(),
            i: 0,
            word: String::new(),
            in_word: false,
            cur: Segment::default(),
            out: Vec::new(),
            bad: None,
            write_next: false,
            next_piped: false,
        }
    }

    fn mark(&mut self, why: &'static str) {
        self.bad.get_or_insert(why);
    }

    fn peek(&self, k: usize) -> Option<char> {
        self.chars.get(self.i + k).copied()
    }

    fn run(&mut self) {
        while let Some(c) = self.peek(0) {
            self.i += 1;
            self.step(c);
        }
        self.end_word();
        self.end_segment(false);
    }

    fn step(&mut self, c: char) {
        match c {
            ' ' | '\t' | '\r' => self.end_word(),
            '\n' | ';' | '(' | ')' => self.split(false),
            '&' => {
                if self.peek(0) == Some('&') {
                    self.i += 1;
                }
                self.split(false);
            }
            '|' => {
                let pipe = self.peek(0) != Some('|');
                if !pipe {
                    self.i += 1;
                }
                self.split(pipe);
            }
            '>' | '<' => self.redirect(c),
            '#' if !self.in_word => self.skip_comment(),
            _ => self.piece(c),
        }
    }

    /// Characters that belong to a word: quotes, escapes, expansions.
    fn piece(&mut self, c: char) {
        match c {
            '\\' => self.escape(),
            '\'' => self.single(),
            '"' => self.double(),
            '$' => self.dollar(),
            '`' => self.backtick(),
            _ => self.push(c),
        }
    }

    fn push(&mut self, c: char) {
        self.word.push(c);
        self.in_word = true;
    }

    fn skip_comment(&mut self) {
        while self.peek(0).is_some_and(|c| c != '\n') {
            self.i += 1;
        }
    }

    fn escape(&mut self) {
        match self.peek(0) {
            Some('\n') => self.i += 1,
            Some(c) => {
                self.i += 1;
                self.push(c);
            }
            None => self.mark("syntax"),
        }
    }

    fn single(&mut self) {
        self.in_word = true;
        loop {
            match self.peek(0) {
                None => return self.mark("syntax"),
                Some('\'') => {
                    self.i += 1;
                    return;
                }
                Some(c) => {
                    self.i += 1;
                    self.word.push(c);
                }
            }
        }
    }

    fn double(&mut self) {
        self.in_word = true;
        loop {
            let Some(c) = self.peek(0) else {
                return self.mark("syntax");
            };
            self.i += 1;
            match c {
                '"' => return,
                '\\' => match self.peek(0) {
                    Some(n @ ('"' | '\\' | '$' | '`')) => {
                        self.i += 1;
                        self.word.push(n);
                    }
                    _ => self.word.push('\\'),
                },
                '$' => self.dollar(),
                '`' => self.backtick(),
                _ => self.word.push(c),
            }
        }
    }

    fn dollar(&mut self) {
        match self.peek(0) {
            Some('(') if self.peek(1) == Some('(') => {
                self.mark("dynamic");
                self.i += 2;
            }
            Some('(') => {
                self.i += 1;
                let inner = self.group(')');
                self.nested(inner);
            }
            Some('{') => {
                self.i += 1;
                let name = self.group('}');
                self.variable(&name);
            }
            Some(c) if c.is_ascii_alphabetic() || c == '_' => {
                let mut name = String::new();
                while let Some(c) = self
                    .peek(0)
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
                {
                    name.push(c);
                    self.i += 1;
                }
                self.variable(&name);
            }
            _ => self.push('$'),
        }
    }

    /// `$HOME` is the home folder; any other variable is unknown.
    fn variable(&mut self, name: &str) {
        self.in_word = true;
        if name == "HOME" && self.word.is_empty() {
            self.word.push('~');
        } else {
            self.mark("variable");
            self.word.push('$');
        }
    }

    fn backtick(&mut self) {
        let inner = self.group('`');
        self.nested(inner);
    }

    /// The text up to the matching `close`, with parentheses nested.
    fn group(&mut self, close: char) -> String {
        let (mut depth, mut text) = (0usize, String::new());
        while let Some(c) = self.peek(0) {
            self.i += 1;
            if c == close && depth == 0 {
                return text;
            }
            match c {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                _ => {}
            }
            text.push(c);
        }
        self.mark("syntax");
        text
    }

    /// A command inside `$( )` or backticks: its segments join the list, and
    /// the word that holds its output is unknown.
    fn nested(&mut self, inner: String) {
        let sub = parse(&inner);
        if let Some(why) = sub.unreadable {
            self.mark(why);
        }
        self.out.extend(sub.segments);
        self.mark("dynamic");
        self.in_word = true;
        self.word.push('\u{1}');
    }

    fn redirect(&mut self, c: char) {
        // `2>&1`: the digit is a file descriptor, not a word
        if self.in_word && self.word.chars().all(|d| d.is_ascii_digit()) {
            self.word.clear();
            self.in_word = false;
        }
        self.end_word();
        let mut op = c.to_string();
        if self.peek(0) == Some(c) {
            self.i += 1;
            op.push(c);
        }
        if op == "<<" {
            self.mark("heredoc");
        } else if c == '>' && self.peek(0) != Some('&') {
            self.write_next = true;
        } else if self.peek(0) == Some('&') {
            self.i += 1;
            while self.peek(0).is_some_and(|d| d.is_ascii_digit() || d == '-') {
                self.i += 1;
            }
        }
    }

    fn end_word(&mut self) {
        if !self.in_word {
            return;
        }
        let w = std::mem::take(&mut self.word);
        self.in_word = false;
        if std::mem::take(&mut self.write_next) {
            self.cur.writes.push(w);
        } else {
            self.cur.words.push(w);
        }
    }

    fn split(&mut self, pipe: bool) {
        self.end_word();
        self.end_segment(pipe);
    }

    fn end_segment(&mut self, pipe: bool) {
        let mut seg = std::mem::take(&mut self.cur);
        seg.piped = self.next_piped;
        self.next_piped = pipe;
        if !seg.words.is_empty() || !seg.writes.is_empty() {
            self.out.push(seg);
        }
    }

    fn finish(mut self) -> Parsed {
        let mut segments = Vec::new();
        for seg in std::mem::take(&mut self.out) {
            let seg = strip_wrappers(seg);
            if let Some(why) = opaque(&seg) {
                self.mark(why);
            }
            segments.push(seg);
        }
        Parsed {
            segments,
            unreadable: self.bad,
        }
    }
}

fn is_assignment(w: &str) -> bool {
    let Some((name, _)) = w.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The program's name without its folder: `/bin/rm` is `rm`.
pub(super) fn program(words: &[String]) -> &str {
    let w = words.first().map_or("", String::as_str);
    w.rsplit('/').next().unwrap_or(w)
}

/// Drop `FOO=bar` in front and wrappers like `time` and `env`.
fn strip_wrappers(mut seg: Segment) -> Segment {
    loop {
        let skip = match seg.words.first() {
            Some(w) if is_assignment(w) => 1,
            Some(_) if WRAPPERS.contains(&program(&seg.words)) => {
                1 + seg.words[1..]
                    .iter()
                    .take_while(|w| w.starts_with('-') || is_assignment(w))
                    .count()
            }
            _ => return seg,
        };
        seg.words.drain(..skip);
    }
}

/// Why a segment runs something that cannot be seen, if it does.
fn opaque(seg: &Segment) -> Option<&'static str> {
    let prog = program(&seg.words);
    let args = seg.words.get(1..).unwrap_or_default();
    if OPAQUE.contains(&prog) {
        return Some("shell");
    }
    let flags = INLINE.iter().find(|(p, _)| *p == prog).map(|(_, f)| *f)?;
    args.iter()
        .any(|a| flags.contains(&a.as_str()))
        .then_some("inline")
}

#[cfg(test)]
mod tests;
