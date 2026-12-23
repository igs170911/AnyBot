// Generated from the Rust types in crates/agent by `make gen-types`. Do not edit.
import type { AttachmentInfo, MarginNote, MemoryUse, StepDetail, ToolState } from "../chatTypes";
import type { GateAskedBody } from "./events";

export type TurnStatus = "running" | "done" | "stopped" | "failed" | "interrupted";

export type TurnError = { 
/**
 * Error kind name, e.g. `quota_exceeded`.
 */
kind: string | null, 
/**
 * Short message for the user.
 */
message: string, };

export type ResumeTool = { 
/**
 * The tool.
 */
name: string, 
/**
 * `maybe` (it may have run), `not_run`, or `done`.
 */
state: "maybe" | "not_run" | "done", };

export type StepLine = { 
/**
 * The call's id.
 */
id: string, 
/**
 * The tool.
 */
name: string, 
/**
 * The arguments.
 */
args: unknown, 
/**
 * `waiting` (for the user's permission), `running`, `done`, `failed`,
 * `denied` or `stopped`.
 */
state: ToolState, 
/**
 * What it returned, once it has.
 */
result: string | null, 
/**
 * Whether `result` is only its start: a page of the conversation sends the start of a long
 * result, and opening the step reads the rest.
 */
cut?: boolean | null, 
/**
 * How the approval card was answered (`allow_once`, `deny_always`,
 * `timeout`, …), if one was shown for this call.
 */
decision?: string | null, 
/**
 * The output so far, while a command is still running.
 */
live?: string | null, 
/**
 * More for the list to show (a diff), once it has finished.
 */
detail?: StepDetail | null, 
/**
 * How long it took, in milliseconds.
 */
duration_ms: number | null, 
/**
 * Seq of the event that named the call.
 */
seq: number, 
/**
 * How much of the turn's text (UTF-16 units, as the page counts) was written when the call
 * was made: what comes before is what the Bot said on the way, what comes after the last
 * call is its answer.
 */
at?: number, };

export type LoopCard = { "kind": "limit", 
/**
 * Steps done.
 */
steps: number, 
/**
 * The limit that was reached.
 */
limit: number, } | { "kind": "stuck", 
/**
 * What counted as stuck.
 */
reason: string, 
/**
 * Where it is stuck.
 */
summary: string, 
/**
 * What it tried.
 */
tried: string, 
/**
 * Why that did not work.
 */
why: string, 
/**
 * Other ways to go on.
 */
methods: Array<string>, 
/**
 * What it needs from the user.
 */
need: string, } | { "kind": "approve" } & GateAskedBody | { "kind": "ask", 
/**
 * The call that asks.
 */
id: string, 
/**
 * The question.
 */
question: string, 
/**
 * Choices to click; the user may also type.
 */
choices: Array<string>, 
/**
 * When it stops waiting.
 */
deadline_ms: number, 
/**
 * The picture the card opens for the person (`browser`, `screen:<machine id>`), when the
 * Bot hands a step over on it (#670).
 */
show?: string | null, };

export type GoalVerdict = { 
/**
 * `goal` or `check`.
 */
scope: "goal" | "check", passed: boolean, 
/**
 * What is still missing, one line each.
 */
gaps: Array<string>, 
/**
 * Which check of the turn it was (from 1).
 */
round: number, 
/**
 * Only the person can get it past what blocks it.
 */
needs_person: boolean, 
/**
 * The check gave no verdict.
 */
unclear: boolean, };

export type LoopView = { 
/**
 * The tools called, in order.
 */
steps: Array<StepLine>, 
/**
 * The card the turn waits at, if it does.
 */
card?: LoopCard | null, 
/**
 * The tools of an interrupted turn.
 */
resume: Array<ResumeTool>, 
/**
 * The latest check of the goal or of /check this turn ran, if it ran one.
 */
verdict?: GoalVerdict | null, };

export type AskedBy = { 
/**
 * The Bot that asked.
 */
bot_id: number, 
/**
 * Its name when it asked.
 */
name: string, 
/**
 * The conversation it asked from.
 */
thread_id: number, 
/**
 * Its turn that made the call.
 */
turn_id: number, 
/**
 * An event of that call in its conversation, to scroll back to; absent in old questions.
 */
seq?: number | null, };

export type ChatItem = { "kind": "user", 
/**
 * Seq of the event.
 */
seq: number, 
/**
 * Time, milliseconds since the Unix epoch.
 */
at_ms: number, 
/**
 * What was said.
 */
text: string, 
/**
 * The sender's id for it, if any.
 */
client_id?: string | null, 
/**
 * Said while a turn was working (or to the card it waited at): that turn read it, so it
 * is not a message waiting for an answer of its own.
 */
interjected?: boolean, 
/**
 * Files sent with it: `{id, name, bytes, image, mime}` each.
 */
attachments: AttachmentInfo[], 
/**
 * The memory found for it, best first, each with why (FR-mem-29); empty when none.
 */
memory: MemoryUse[], 
/**
 * The Bot that asked this one (`ask_bot`): the message is its question.
 */
asked_by?: AskedBy | null, 
/**
 * Emoji the Bot put on this message (FR-chat-18), in the order it added them.
 */
bot_reactions?: Array<string>, } | { "kind": "bot", 
/**
 * Turn number within the thread.
 */
turn_id: number, 
/**
 * Seq of the first event of the turn.
 */
seq: number, 
/**
 * Seq of the last event of the turn seen so far.
 */
end_seq: number, 
/**
 * Time of that event.
 */
at_ms: number, 
/**
 * The text so far, or all of it.
 */
text: string, 
/**
 * How it stands.
 */
status: TurnStatus, 
/**
 * Deterministic task assessment from `turn.ended`, when present (INV-rule-3).
 */
assessment?: string | null, 
/**
 * Whether the text was cut short.
 */
interrupted: boolean, 
/**
 * What the model said, when the rules changed it (09-2, FR-rule-6).
 */
original?: string | null, 
/**
 * Service used last.
 */
provider_id?: number | null, 
/**
 * Model used last.
 */
model: string | null, 
/**
 * How long the turn took.
 */
duration_ms: number | null, 
/**
 * Input tokens.
 */
input: number | null, 
/**
 * Output tokens.
 */
output: number | null, 
/**
 * The error, when failed.
 */
error: TurnError | null, 
/**
 * Notes such as a model switch.
 */
notes: Array<string>, 
/**
 * The group member who answered, in a group chat.
 */
speaker: number | null, 
/**
 * Place in a group round: which answer this is (from 1).
 */
nth: number | null, 
/**
 * How many answers the round planned when this one started.
 */
total: number | null, 
/**
 * Earlier answers this one replaced (regenerated), oldest first.
 */
versions: Array<Extract<ChatItem, { kind: "bot" }>>, 
/**
 * Emoji the person put on this answer, in the order they were added.
 */
reactions: Array<string>, 
/**
 * The tools called, in order.
 */
steps: Array<StepLine>, 
/**
 * The card the turn waits at, if it does.
 */
card?: LoopCard | null, 
/**
 * The tools of an interrupted turn.
 */
resume: Array<ResumeTool>, 
/**
 * The latest check of the goal or of /check this turn ran, if it ran one.
 */
verdict?: GoalVerdict | null, } | { "kind": "summary", 
/**
 * Seq of the event.
 */
seq: number, 
/**
 * Time, milliseconds since the Unix epoch.
 */
at_ms: number, 
/**
 * The summary.
 */
text: string, } | { "kind": "margin", 
/**
 * Seq of the event.
 */
seq: number, 
/**
 * Time, milliseconds since the Unix epoch.
 */
at_ms: number, 
/**
 * Each note written, with what it was before (FR-mem-27).
 */
items: MarginNote[], } | { "kind": "notice", 
/**
 * Seq of the event.
 */
seq: number, 
/**
 * Time, milliseconds since the Unix epoch.
 */
at_ms: number, 
/**
 * What the line says.
 */
text: string, };

export type QueuedMessage = { 
/**
 * Seq of the `interject.queued` event; names the item.
 */
seq: number, 
/**
 * Time queued.
 */
at_ms: number, 
/**
 * What was said.
 */
text: string, 
/**
 * Sent with "interject now" (it will stop the turn), not just queued.
 */
now: boolean, 
/**
 * Files sent with it.
 */
attachments: AttachmentInfo[], };

export type ForkInfo = { 
/**
 * The source thread.
 */
thread_id: number, 
/**
 * Its title.
 */
title: string, 
/**
 * The last message copied.
 */
seq: number, };

export type MessagesPage = { 
/**
 * Conversation items, oldest first.
 */
items: Array<ChatItem>, 
/**
 * Messages waiting for the running turn to end.
 */
queue: Array<QueuedMessage>, 
/**
 * Whether a turn is running now.
 */
running: boolean, 
/**
 * Whether a message waits for a free slot of the Bot.
 */
queued: boolean, 
/**
 * Whether older items exist.
 */
has_more: boolean, 
/**
 * Pass as `before` to get the next older page.
 */
next_before: number | null, 
/**
 * Seq up to which the page is complete; live events after it are new.
 */
last_seq: number, 
/**
 * Messages copied from the thread this one was forked from; only
 * sent with the oldest page.
 */
inherited: Array<ChatItem>, 
/**
 * Where the thread was forked from, if it was.
 */
forked_from: ForkInfo | null, 
/**
 * How far the asking device had read before this page (0 when the
 * caller did not say which device); the server fills it in.
 */
read_seq: number, 
/**
 * The thread's latest work notes (the plan or goal it follows); only
 * sent with the newest page.
 */
work_notes: string | null, };
