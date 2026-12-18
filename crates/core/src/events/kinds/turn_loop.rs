//! Event kinds of the loop of a turn: its cards, hints, work notes, summaries and the check of a goal, and what
//! the screen of an MCP App in the chat did (its tool calls, the context it leaves for the next turn).

use super::super::Ty::{Arr, Bool, Int, Obj, Str, Strs, Ts};
use super::super::{EventDef, f, null, opt};
use super::ev;

pub(super) const LOOP: [EventDef; 10] = [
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
];
