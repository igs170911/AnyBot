//! The list of event kinds. A new kind, or a new body field, is added here
//! first; raise `version` when old readers would read a body wrongly.

mod admin;
mod turn_loop;

use super::Ty::{Any, Arr, Bool, Int, Obj, Str, Strs, Ts};
use super::{EventDef, Field, f, null, opt};

const ATTACHMENTS: super::Ty = Ts(
    "{ id: string; name: string; bytes: number; image: boolean; mime: string; inbox?: string }[]",
);
const ASKED_BY: super::Ty =
    Ts("{ bot_id: number; name: string; thread_id: number; turn_id: number; chain: number[] }");
const CANVAS: super::Ty = Ts("{ id: number; name: string }");
const MODEL_REF: super::Ty = Ts("{ provider_id: number; model: string; label: string }");

const fn ev(kind: &'static str, doc: &'static str, fields: &'static [Field]) -> EventDef {
    EventDef {
        kind,
        version: 1,
        doc,
        fields,
    }
}

const CHAT: [EventDef; 7] = [
    ev(
        "chat.user",
        "a message of the person; starts a task",
        &[
            f("text", Str),
            opt("attachments", ATTACHMENTS),
            opt("from_queue", Int),
            opt("interjected", Bool),
            opt("asked_by", ASKED_BY),
            opt("canvas", CANVAS),
            opt("voice", Bool),
        ],
    ),
    ev(
        "chat.imported",
        "a message brought from the old version (wiki 22): who wrote it, its words, its own time and the tools a reply used, one line each",
        &[
            f("role", Ts("\"user\" | \"bot\"")),
            f("text", Str),
            f("at", Int),
            opt("tools", Strs),
        ],
    ),
    ev(
        "chat.notice",
        "a line of the chat itself",
        &[f("text", Str)],
    ),
    ev(
        "chat.reaction",
        "an emoji put on or taken off an answer (the person's) or a message of the person (the Bot's, actor bot)",
        &[f("target_seq", Int), f("emoji", Str), f("on", Bool)],
    ),
    ev(
        "interject.queued",
        "a message waiting for the running turn",
        &[
            f("text", Str),
            f("now", Bool),
            opt("attachments", ATTACHMENTS),
            opt("canvas", CANVAS),
            opt("voice", Bool),
        ],
    ),
    ev(
        "interject.cancelled",
        "a waiting message was taken back",
        &[f("queue_seq", Int), opt("returned", Bool)],
    ),
    ev(
        "interject.promoted",
        "a waiting message goes in now",
        &[f("queue_seq", Int)],
    ),
];

const TURN: [EventDef; 17] = [
    ev(
        "turn.started",
        "a turn of the Bot begins",
        &[
            opt("provider_id", Int),
            opt("model", Str),
            opt("speaker", Int),
            opt("regenerates", Int),
            opt("nth", Int),
            opt("total", Int),
        ],
    ),
    ev(
        "turn.ended",
        "a turn ends: done, stopped, failed or interrupted",
        &[
            f(
                "reason",
                Ts("\"done\" | \"stopped\" | \"failed\" | \"interrupted\""),
            ),
            opt(
                "assessment",
                Ts(
                    "\"not_applicable\" | \"pending\" | \"verified\" | \"unverified\" | \"partial\" | \"blocked\" | \"failed\"",
                ),
            ),
            opt("open_effects", Int),
            f("usage", Obj),
            opt("steps", Int),
            opt("duration_ms", Int),
            opt("provider_id", Int),
            opt("model", Str),
            opt("error_kind", Str),
            opt("message", Str),
            opt(
                "resume",
                Ts("{ name: string; state: \"maybe\" | \"not_run\" }[]"),
            ),
        ],
    ),
    ev("turn.note", "a note under the answer", &[f("text", Str)]),
    ev(
        "presentation.decided",
        "what presentation the answer could take (M4 U-3)",
        &[
            f("eligible", Bool),
            f("kind", Str),
            f("reason", Str),
            f("mode", Str),
        ],
    ),
    ev(
        "presentation.rendered",
        "a native UI surface or visual component was rendered for the answer",
        &[f("surface_id", Str), f("kind", Str), f("reason", Str)],
    ),
    ev(
        "presentation.fallback",
        "presentation fell back to plain text without blocking the answer",
        &[f("kind", Str), f("reason", Str)],
    ),
    ev(
        "ui.surface.created",
        "a validated native UI surface was created and persisted",
        &[f("surface_id", Str), f("revision", Int), f("spec", Any)],
    ),
    ev(
        "ui.surface.updated",
        "an existing native UI surface was updated to a new revision",
        &[
            f("surface_id", Str),
            f("revision", Int),
            f("base_revision", Int),
            f("spec", Any),
        ],
    ),
    ev(
        "ui.surface.removed",
        "a native UI surface was removed",
        &[f("surface_id", Str)],
    ),
    ev(
        "ui.action.recorded",
        "a user interaction on a native UI surface was recorded",
        &[
            f("surface_id", Str),
            f("action_id", Str),
            f("client_action_id", Str),
            f("kind", Str),
            f("revision", Int),
            opt("payload", Any),
        ],
    ),
    ev(
        "op.reconciled",
        "a human reconciled an unfinished operation after crash/interruption (R-D)",
        &[
            f("id", Str),
            f("resolution", Ts("\"observed\" | \"not_run\"")),
            opt("note", Str),
        ],
    ),
    ev(
        "rule.hit",
        "a rule about text matched (what it changed, or why it failed)",
        &[
            f("rule", Int),
            f("phase", Str),
            f("how", Str),
            opt("from", Str),
            opt("to", Str),
            opt("error", Str),
        ],
    ),
    ev("text.delta", "more text of the answer", &[f("text", Str)]),
    ev(
        "text.done",
        "the whole text of the answer",
        &[
            f("text", Str),
            f("interrupted", Bool),
            opt("final", Str),
            opt("speaker", Int),
            // what the model said before the rules changed it (FR-rule-6)
            opt("original", Str),
        ],
    ),
    EventDef {
        kind: "step.prompt",
        // v2: a message of 4 KiB or more is `{role, blob}`, its JSON kept as a blob
        version: 2,
        doc: "what a step sends to the model (only what was added when it only grew; large messages as blob hashes)",
        fields: &[
            f("step", Int),
            null("model", Str),
            null("provider_id", Int),
            f("est_tokens", Int),
            f("tools", Strs),
            f("messages", Arr),
            opt("after", Ts("{ step: number; len: number }")),
        ],
    },
    ev(
        "step.model",
        "what the model answered in a step",
        &[
            f("step", Int),
            f("text", Str),
            f("calls", Ts("{ id: string; name: string; args: unknown }[]")),
            opt(
                "thinking",
                Ts("{ text: string; signature: string; model: string }"),
            ),
        ],
    ),
    ev(
        "model.call",
        "one call to a model: tokens, time, error",
        &[
            f("provider_id", Int),
            f("model", Str),
            f("input", Int),
            f("output", Int),
            f("cache_read", Int),
            f("cache_write", Int),
            f("duration_ms", Int),
            null("error_kind", Str),
            null("error_message", Str),
            opt("est_input", Int),
            opt("purpose", Str),
        ],
    ),
];

const TOOL: [EventDef; 7] = [
    ev(
        "model.switched",
        "the turn went on with a fallback model",
        &[f("from", MODEL_REF), f("to", MODEL_REF), f("reason", Str)],
    ),
    ev(
        "tool.call",
        "the model asked for a tool",
        &[
            f("id", Str),
            f("name", Str),
            f("args", Any),
            opt("kind", Str),
            opt("step", Any),
            // a call started while the model was still writing it: `args` is what was written then
            opt("partial", Bool),
        ],
    ),
    ev("tool.started", "a tool starts running", &[f("id", Str)]),
    ev(
        "tool.progress",
        "output so far of a running command, or what the step shows while it runs",
        &[f("id", Str), f("text", Str), opt("detail", Any)],
    ),
    EventDef {
        kind: "tool.finished",
        version: 1,
        doc: "a tool's result, as the model got it",
        fields: &[
            f("id", Str),
            f("name", Str),
            f(
                "outcome",
                Ts("\"done\" | \"failed\" | \"denied\" | \"stopped\" | \"unknown\""),
            ),
            f("text", Str),
            f("duration_ms", Int),
            opt("detail", Any),
            opt("cancelled", Bool),
            opt("truncated", Bool),
            opt("progress", Any),
            opt("error_kind", Str),
        ],
    },
    ev(
        "job.started",
        "a command went on in the background",
        &[
            f("id", Int),
            f("command", Str),
            opt("interactive", Bool),
            opt("machine", Int),
            opt("hand_seq", Int),
        ],
    ),
    ev(
        "job.ended",
        "a background command ended",
        &[
            f("id", Int),
            f("command", Str),
            f("exit", Int),
            f("secs", Int),
            null("by", Str),
            null("started_seq", Int),
            opt("tail", Str),
            opt("machine", Int),
            opt("hand_seq", Int),
        ],
    ),
];

const GATE: [EventDef; 5] = [
    ev(
        "gate.decided",
        "the permission gate let a call run or blocked it",
        &[
            f("id", Str),
            f("tool", Str),
            f("mode", Str),
            f("why", Str),
            f("machine", Str),
            f("results", Arr),
            f("result", Str),
            f("by", Str),
            opt("risk", Str),
        ],
    ),
    ev(
        "gate.asked",
        "the permission gate asks the person (approval card)",
        &[
            f("id", Str),
            f("thread_id", Int),
            f("tool", Str),
            f("machine", Str),
            f("mode", Str),
            f("why", Str),
            opt("risk", Str),
            null("unreadable", Str),
            null(
                "rule",
                Ts(
                    "{ id: number; category: string; action: string; target: string; note: string }",
                ),
            ),
            f("shown", Str),
            f(
                "actions",
                Ts(
                    "{ category: string; action: string; target: string; text?: string; outcome: string }[]",
                ),
            ),
            f(
                "drafts",
                Ts("{ category: string; action: string; target: string; machine: string }[]"),
            ),
            opt("allow_always", Bool),
            opt("warning", Str),
            f("deadline_ms", Int),
        ],
    ),
    ev(
        "gate.answered",
        "the approval card was answered",
        &[f("id", Str), f("choice", Str)],
    ),
    ev(
        "gate.rules_changed",
        "a Bot's permission rules changed",
        &[],
    ),
    ev(
        "gate.attachment_blocked",
        "an attachment was refused by a rule",
        &[f("name", Str), f("rule", Str)],
    ),
];

/// Every kind of event the system writes.
pub static EVENTS: &[EventDef] = &LIST;

const LIST: [EventDef; ALL] = concat(&CHAT, &TURN, &TOOL, &turn_loop::LOOP, &GATE, &admin::ADMIN);

const ALL: usize =
    CHAT.len() + TURN.len() + TOOL.len() + turn_loop::LOOP.len() + GATE.len() + admin::ADMIN.len();

const fn concat(
    a: &[EventDef],
    b: &[EventDef],
    c: &[EventDef],
    d: &[EventDef],
    e: &[EventDef],
    g: &[EventDef],
) -> [EventDef; ALL] {
    let parts = [a, b, c, d, e, g];
    let mut out = [CHAT[0]; ALL];
    let (mut i, mut p) = (0, 0);
    while p < parts.len() {
        let mut j = 0;
        while j < parts[p].len() {
            out[i] = parts[p][j];
            i += 1;
            j += 1;
        }
        p += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_family_list_is_in_the_whole_list() {
        assert_eq!(EVENTS.len(), ALL);
        for part in [
            &CHAT[..],
            &TURN,
            &TOOL,
            &turn_loop::LOOP,
            &GATE,
            &admin::ADMIN,
        ] {
            for d in part {
                assert!(EVENTS.contains(d), "{} is missing", d.kind);
            }
        }
    }

    #[test]
    fn the_whole_list_keeps_the_families_in_order() {
        // the same joining at run time: chat first, the admin kinds last
        let joined = concat(&CHAT, &TURN, &TOOL, &turn_loop::LOOP, &GATE, &admin::ADMIN);
        assert_eq!(&joined[..], EVENTS);
        assert_eq!(joined[0].kind, "chat.user");
        assert_eq!(joined[ALL - 1], admin::ADMIN[admin::ADMIN.len() - 1]);
        let d = ev("x.y", "doc", &[]);
        assert_eq!((d.kind, d.version, d.doc), ("x.y", 1, "doc"));
    }
}
