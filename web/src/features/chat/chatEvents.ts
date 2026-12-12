import type { ServerEvent } from "../../lib/api";
import type { AskedBy, MarginNote } from "../../lib/chatTypes";
import { type ChatState, dropPending } from "./chatModel";
import { applyLoopEvent } from "./loopState";
import { reactTo } from "./reactionState";
import {
  type Body,
  filesOf,
  mapTurn,
  memoryOf,
  moreToCome,
  num,
  startTurn,
  str,
  switchNote,
  turnEnded,
} from "./turnEvents";

/** Apply one live event of this thread; events already included are skipped. */
export function applyEvent(state: ChatState, input: ServerEvent): ChatState {
  const ev = input;
  const confirmed =
    ev.client_id !== null &&
    (ev.kind === "chat.user" || ev.kind === "interject.queued");
  if (confirmed && state.pending.some((p) => p.clientId === ev.client_id))
    state = dropPending(state, ev.client_id ?? "");
  if (ev.seq <= state.lastSeq) return state;
  const b = (ev.body ?? {}) as Body;
  const next = { ...state, lastSeq: ev.seq };
  switch (ev.kind) {
    case "chat.user":
      return {
        ...next,
        // a message always starts a turn; its `turn.started` follows
        running: true,
        // a message the person writes answers the card the turn waited at, or starts a new turn:
        // either way no card of an earlier turn stays open
        items: [
          ...state.items.map((i) =>
            i.kind === "bot" && i.card ? { ...i, card: null } : i,
          ),
          {
            kind: "user",
            seq: ev.seq,
            at_ms: ev.at_ms,
            text: str(b.text),
            attachments: filesOf(b),
            memory: [],
            asked_by: (b.asked_by as AskedBy | undefined) ?? null,
          },
        ],
      };
    case "work.notes":
      return { ...next, workNotes: str(b.text) };
    case "memory.carried":
      return {
        ...next,
        items: state.items.map((i) =>
          i.kind === "user" && i.seq === num(b.seq)
            ? { ...i, memory: memoryOf(b) }
            : i,
        ),
      };
    case "memory.noted":
      return Array.isArray(b.items) && b.items.length > 0
        ? {
            ...next,
            items: [
              ...state.items,
              {
                kind: "margin",
                seq: ev.seq,
                at_ms: ev.at_ms,
                items: b.items as MarginNote[],
              },
            ],
          }
        : next;
    case "interject.queued":
      return {
        ...next,
        queue: [
          ...state.queue,
          {
            seq: ev.seq,
            at_ms: ev.at_ms,
            text: str(b.text),
            now: b.now === true,
            attachments: filesOf(b),
          },
        ],
      };
    case "interject.cancelled":
    case "interject.promoted":
      return {
        ...next,
        queue: state.queue.filter((q) => q.seq !== num(b.queue_seq)),
      };
    case "turn.started":
      return {
        ...next,
        running: true,
        queued: false,
        items: startTurn(state.items, num(b.regenerates), {
          kind: "bot",
          turn_id: ev.turn_id ?? 0,
          seq: ev.seq,
          end_seq: ev.seq,
          at_ms: ev.at_ms,
          text: "",
          status: "running",
          interrupted: false,
          model: str(b.model) || null,
          duration_ms: null,
          input: null,
          output: null,
          error: null,
          notes: [],
          speaker: num(b.speaker),
          nth: num(b.nth),
          total: num(b.total),
          versions: [],
          reactions: [],
          steps: [],
          card: null,
          resume: [],
        }),
      };
    case "chat.notice":
      return {
        ...next,
        running: false,
        items: [
          ...state.items,
          { kind: "notice", seq: ev.seq, at_ms: ev.at_ms, text: str(b.text) },
        ],
      };
    case "text.delta":
      return {
        ...next,
        items: mapTurn(state.items, ev.turn_id, (i) => ({
          ...i,
          text: i.text + str(b.text),
        })),
      };
    case "text.done":
      return {
        ...next,
        items: mapTurn(state.items, ev.turn_id, (i) => ({
          ...i,
          text: str(b.text),
          interrupted: b.interrupted === true,
          original: str(b.original) || undefined,
        })),
      };
    case "model.switched":
      return {
        ...next,
        items: mapTurn(state.items, ev.turn_id, (i) => ({
          ...i,
          model: str((b.to as Body | undefined)?.model) || i.model,
          notes: [...i.notes, switchNote(b)],
        })),
      };
    case "turn.note":
      return {
        ...next,
        items: mapTurn(state.items, ev.turn_id, (i) => ({
          ...i,
          notes: [...i.notes, str(b.text)],
        })),
      };
    case "turn.ended": {
      const items = mapTurn(state.items, ev.turn_id, (i) =>
        turnEnded(i, b, ev.seq),
      );
      return { ...next, running: moreToCome(items, ev.turn_id), items };
    }
    case "chat.reaction":
      return {
        ...next,
        items: reactTo(
          state.items,
          num(b.target_seq),
          str(b.emoji),
          b.on !== false,
        ),
      };
    default:
      return applyLoopEvent(next, ev) ?? next;
  }
}
