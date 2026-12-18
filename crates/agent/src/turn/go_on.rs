//! A turn whose model stops talking with work left (#561: one sentence, done to the end): its own work notes still
//! have unchecked items, or it only said what it will do next ("I'll add the posts next") and called nothing. Open models often stop
//! that way; like browser-use and OpenHands, the loop does not take such an answer as the end and tells it to go on.

/// How many times one turn is told to go on (a model that keeps stopping is let stop then).
pub(super) const MAX_GO_ON: u32 = anybot_core::limits::TURN_MAX_GO_ON;
/// Answers longer than this are a report, not a sentence about the next step.
const SHORT: usize = 240;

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

/// The hint that sends the model on, when its answer `said` is not the end of the work.
pub(super) fn unfinished(notes: Option<&str>, said: &str) -> Option<String> {
    let open = notes.map(|n| open_items(n, 5)).unwrap_or_default();
    if !open.is_empty() {
        return Some(crate::words::go_on_open(&open));
    }
    let said = said.trim();
    let asks = said.ends_with('？') || said.ends_with('?');
    let next =
        said.chars().count() <= SHORT && crate::words::NEXT_STEP.iter().any(|w| said.contains(w));
    (next && !asks).then(|| crate::words::GO_ON_NEXT.to_owned())
}

#[cfg(test)]
#[path = "go_on_bug_props_tests.rs"]
mod bug_props_tests;
#[cfg(test)]
#[path = "go_on_tests.rs"]
mod tests;
