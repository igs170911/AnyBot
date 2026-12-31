//! A turn whose model stops talking with work left (#561: one sentence, done to the end): its own work notes still
//! have unchecked items, or it only said what it will do next ("I'll add the posts next") and called nothing. Open models often stop
//! that way; like browser-use and OpenHands, the loop does not take such an answer as the end and tells it to go on.

/// How many times one turn is told to go on (a model that keeps stopping is let stop then).
pub(super) const MAX_GO_ON: u32 = anybot_core::limits::TURN_MAX_GO_ON;
/// Answers longer than this are a report, not a sentence about the next step; of those only the last paragraph is read
/// ([`leaves_off`]).
const SHORT: usize = 240;
/// [`crate::goal_words::LEADS_ON`] in English (lower case).
const LEADS_ON_EN: &[&str] = &[
    "next is ",
    "next i",
    "next, i",
    "next up",
    "now i'll",
    "i'll wait",
    "i'll continue",
    "i'll keep",
];
/// Answers longer than this are a full report, not a short "I'll tell you when it's done" hand-off.
const DEFERRED_SHORT: usize = 400;

/// English deferred report-back phrases (case-insensitive).
const DEFERRED_EN: &[&str] = &[
    "let you know when",
    "let you know once",
    "notify you when",
    "notify you once",
    "tell you when it",
    "tell you once",
    "report back when",
    "report back once",
    "update you when",
    "update you once",
    "ping you when",
    "get back to you when",
    "get back to you once",
    "send it to you once",
    "send it over once",
];

/// The open items of the notes (`- [ ] …`), at most `n`.
fn open_items(notes: &str, n: usize) -> Vec<&str> {
    notes
        .lines()
        .map(str::trim)
        .filter_map(|l| l.strip_prefix("- [ ]").or_else(|| l.strip_prefix("* [ ]")))
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(n)
        .collect()
}

/// How many times in a row a turn with an open goal may stop again without a tool call before the person is asked.
pub(super) const GOAL_IDLE: u32 = anybot_core::limits::TURN_GOAL_IDLE_MAX;

/// The goal set with /goal, while it is an open item of the notes (#goal: done to the end, it does not stop).
pub(super) fn open_goal(notes: Option<&str>) -> Option<String> {
    crate::goal::notes::goal(notes?)
        .filter(|g| !g.ticked)
        .map(|g| g.text)
}

/// Whether one sentence says "once it finishes, I'll tell/notify/send you" (not past-tense "already done").
fn sentence_promises_later(sentence: &str) -> bool {
    use crate::goal_words::{
        DEFERRED_ALREADY, DEFERRED_ALREADY_SHORT, DEFERRED_COMPLETE, DEFERRED_NOTIFY,
    };
    for cue in DEFERRED_COMPLETE {
        let Some(pos) = sentence.find(cue) else {
            continue;
        };
        let clause_before = sentence[..pos]
            .rsplit(['\u{ff0c}', ',', '\u{3001}'])
            .next()
            .unwrap_or_default()
            .trim();
        if clause_before.contains(DEFERRED_ALREADY)
            || clause_before.ends_with(DEFERRED_ALREADY_SHORT)
        {
            continue;
        }
        let after = &sentence[pos + cue.len()..];
        let matched = DEFERRED_NOTIFY.iter().any(|n| {
            after.find(n).is_some_and(|j| {
                let between = &after[..j];
                between.chars().count() <= 12 && !between.contains(DEFERRED_ALREADY)
            })
        });
        if matched {
            return true;
        }
    }
    false
}

/// Whether `said` promises to report back later when a running task finishes.
pub(super) fn deferred_promise(said: &str) -> bool {
    let said = said.trim();
    if said.is_empty()
        || said.ends_with('\u{ff1f}')
        || said.ends_with('?')
        || said.chars().count() > DEFERRED_SHORT
    {
        return false;
    }
    let lower = said.to_lowercase();
    if DEFERRED_EN.iter().any(|p| lower.contains(p)) {
        return true;
    }
    said.split([
        '\u{3002}', '\u{ff01}', '!', '\u{ff1f}', '?', '\n', '\u{ff1b}', ';',
    ])
    .any(sentence_promises_later)
}

/// Whether a long answer ends with what the Bot does next instead of a result (INV-turn-10). An external Agent's
/// answer is all it said on the way, thousands of characters after half an hour, so its length does not make it a report.
fn leaves_off(said: &str) -> bool {
    use crate::goal_words::{LEADS_ON, TO_PERSON};
    let last = crate::goal::bail::last_paragraph(said);
    if last.len() == said.len() || last.chars().count() > SHORT || last.contains("```") {
        return false;
    }
    let start = last.trim_start_matches(['-', '*', '#', '>', ' ']);
    let lower = start.to_lowercase();
    let english = LEADS_ON_EN.iter().any(|w| lower.starts_with(w))
        && !lower
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| matches!(w, "you" | "your" | "if"));
    (english || LEADS_ON.iter().any(|w| start.starts_with(w)))
        && !TO_PERSON.iter().any(|w| start.contains(w))
}

/// The hint that sends the model on, when its answer `said` is not the end of the work.
/// `has_auto_job` is true when a non-interactive background command is still running and will auto-wake the Bot on exit.
pub(super) fn unfinished(notes: Option<&str>, said: &str, has_auto_job: bool) -> Option<String> {
    let open = notes.map(|n| open_items(n, 5)).unwrap_or_default();
    if !open.is_empty() {
        return Some(crate::words::go_on_open(&open));
    }
    if deferred_promise(said) {
        return (!has_auto_job).then(|| crate::goal_words::GO_ON_DEFERRED_NO_JOB.to_owned());
    }
    let said = said.trim();
    let asks = said.ends_with('\u{ff1f}') || said.ends_with('?');
    let next = if said.chars().count() <= SHORT {
        crate::words::NEXT_STEP.iter().any(|w| said.contains(w))
    } else {
        leaves_off(said)
    };
    (next && !asks).then(|| crate::words::GO_ON_NEXT.to_owned())
}

#[cfg(test)]
#[path = "go_on_bug_props_tests.rs"]
mod bug_props_tests;
#[cfg(test)]
#[path = "go_on_tests.rs"]
mod tests;
