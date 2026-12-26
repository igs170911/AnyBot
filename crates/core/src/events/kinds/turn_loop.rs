//! Event kinds of the loop of a turn: its cards, hints, work notes, summaries and the check of a goal, and what
//! the screen of an MCP App in the chat did (its tool calls, the context it leaves for the next turn).

use super::super::Ty::{Arr, Bool, Int, Obj, Str, Strs, Ts};
use super::super::{EventDef, f, null, opt};
use super::ev;

pub(super) const LOOP: [EventDef; 18] = [
    ev(
        "loop.paused",
        "the turn waits at a card: step limit, stuck, or a question to the person",
        &[
            f("kind", Ts("\"limit\" | \"stuck\" | \"ask\"")),
            opt("steps", Int),
            opt("limit", Int),
            opt("reason", Str),
            opt("summary", Str),
            opt("tried", Str),
            opt("why", Str),
            opt("methods", Strs),
            opt("need", Str),
            opt("id", Str),
            opt("question", Str),
            opt("choices", Strs),
            opt("deadline_ms", Int),
            opt("show", Str),
        ],
    ),
    ev(
        "loop.resolved",
        "the card was answered",
        &[f("kind", Str), f("decision", Str), opt("id", Str)],
    ),
    ev(
        "loop.auto",
        "the card was answered by itself",
        &[f("text", Str)],
    ),
    ev(
        "loop.hint",
        "a reminder only the model sees",
        &[f("text", Str), opt("jobs", Arr)],
    ),
    ev(
        "work.notes",
        "the Bot's own work notes, kept through a summary",
        &[f("text", Str)],
    ),
    ev(
        "context.collapsed",
        "long tool results before a point are folded",
        &[f("before_seq", Int)],
    ),
    ev(
        "context.summary",
        "everything before a point was summarised",
        &[
            f("text", Str),
            f("keep_from_seq", Int),
            f("recent_user", Strs),
            null("state", Str),
            opt("manual", Bool),
            opt("usage", Obj),
        ],
    ),
    ev(
        "goal.verdict",
        "the independent check of a goal or of /check: passed or not, and what is missing",
        &[
            f("scope", Ts("\"goal\" | \"check\"")),
            f("passed", Bool),
            f("gaps", Strs),
            f("round", Int),
            opt("needs_person", Bool),
            opt("unclear", Bool),
        ],
    ),
    ev(
        "mcp.app_call",
        "the screen of an MCP App in the chat called a tool of its server (the person said yes when it changes things)",
        &[
            f("server_id", Int),
            f("server", Str),
            f("tool", Str),
            f("ok", Bool),
            f("confirmed", Bool),
            opt("code", Str),
        ],
    ),
    ev(
        "mcp.app_context",
        "the screen of an MCP App in the chat left context for the model; the newest per app goes with the next message",
        &[
            f("server_id", Int),
            f("server", Str),
            f("tool", Str),
            f("text", Str),
        ],
    ),
    ev(
        "project.kept",
        "the project of the conversation as it was when a turn started or ended: the snapshot, or why there is none",
        &[
            f("at", Ts("\"start\" | \"end\"")),
            null("tree", Str),
            opt("why", Str),
            opt("skipped", Strs),
        ],
    ),
    ev(
        "project.restored",
        "the person put files of the project back: how it was before and what it was made",
        &[
            opt("to_seq", Int),
            opt("undoes", Int),
            f("before", Str),
            f("after", Str),
            f("count", Int),
            f("files", Strs),
        ],
    ),
    ev(
        "review.started",
        "the Bot starts to check what the conversation changed in its project; what an earlier check marked no longer counts",
        &[],
    ),
    ev(
        "review.mark",
        "the check found something wrong at a line of the changes",
        &[
            f("path", Str),
            f("gone", Bool),
            f("no", Int),
            f("code", Str),
            f("text", Str),
        ],
    ),
    ev(
        "review.dropped",
        "the person put away what the check marked",
        &[f("mark", Int)],
    ),
    ev(
        "follow.set",
        "the conversation comes back to its work by itself at a time: a look the Bot planned, or another try after the model service failed",
        &[f("why", Ts("\"check\" | \"retry\"")), f("due_ms", Int)],
    ),
    ev(
        "follow.ended",
        "that time is over: it came, or it is not wanted any more",
        &[
            f("why", Ts("\"check\" | \"retry\"")),
            f("by", Ts("\"due\" | \"bot\" | \"user\"")),
        ],
    ),
    ev(
        "follow.gave_up",
        "a turn failed and nothing more is tried by itself: the person is needed",
        &[f("message", Str)],
    ),
];
