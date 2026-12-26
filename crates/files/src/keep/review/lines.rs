//! The lines of a patch with their numbers, counted as the page counts them
//! (`web/src/features/chat/changes/patch.ts`).

/// Which file a line is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    /// Lines that did not change were left out here.
    Gap,
    /// In both.
    Same,
    /// Only in the file as it is now.
    New,
    /// Only in the file as it was.
    Old,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Line<'a> {
    pub side: Side,
    /// Its number in the file as it is now; as it was, for [`Side::Old`].
    pub no: u32,
    pub text: &'a str,
}

/// Where the two sides of a part begin: `@@ -4,3 +5,2 @@`.
fn starts(head: &str) -> Option<(u32, u32)> {
    let mut words = head.strip_prefix("@@ -")?.split(' ');
    let first = |w: &str| w.split(',').next()?.parse().ok();
    let was = first(words.next()?)?;
    Some((was, first(words.next()?.strip_prefix('+')?)?))
}

pub(super) fn lines(patch: &str) -> Vec<Line<'_>> {
    let (mut was, mut now) = (1, 1);
    let mut out: Vec<Line<'_>> = Vec::new();
    let patch = patch.strip_suffix('\n').unwrap_or(patch);
    for raw in patch.split('\n') {
        if let Some((w, n)) = starts(raw) {
            (was, now) = (w, n);
            if !out.is_empty() || now > 1 {
                out.push(Line {
                    side: Side::Gap,
                    no: now,
                    text: "",
                });
            }
            continue;
        }
        let (side, no) = match raw.chars().next() {
            Some('+') => (Side::New, now),
            Some('-') => (Side::Old, was),
            Some(' ') => (Side::Same, now),
            // git's own remark that a file ends without a line break
            _ => continue,
        };
        was += u32::from(side != Side::New);
        now += u32::from(side != Side::Old);
        out.push(Line {
            side,
            no,
            text: &raw[1..],
        });
    }
    out
}
