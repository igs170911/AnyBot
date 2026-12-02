import { t } from "../../i18n";
import type {
  AttachmentInfo,
  BotItem,
  ChatItem,
  MessagesPage,
  QueuedMessage,
  ServerEvent,
} from "../../lib/api";
import { codedText } from "../../lib/codedText";
import { applyLoopEvent, closeSteps, resumeOf } from "./loopState";
import { firstUnread, reactTo } from "./reactions";

/** A message the user just sent that the server has not confirmed yet. */
export type PendingMessage = {
  clientId: string;
  text: string;
  mode: "queue" | "now";
  failed: boolean;
  /** The server has stored it; the event has not come back yet. */
  sent?: boolean;
  /** Files sent with it. */
  files?: AttachmentInfo[];
};

/** The small line under a message that is not in the chat yet. */
export function pendingStatus(p: PendingMessage): string {
  if (p.failed) return t("chat.status.failed");
  return p.sent ? t("chat.status.sent") : t("chat.status.sending");
}

/** The small line under a message waiting in the queue. */
export function queuedStatus(q: QueuedMessage): string {
  return q.now ? t("chat.status.queuedNow") : t("chat.status.queued");
}

/** The POST went through: the bubble now says 已送出 until its event arrives. */
export function markSent(state: ChatState, clientId: string): ChatState {
  return {
    ...state,
    pending: state.pending.map((p) =>
      p.clientId === clientId ? { ...p, sent: true } : p,
    ),
  };
}

/** What the chat view shows, kept up to date from the event stream. */
export type ChatState = {
  items: ChatItem[];
  queue: QueuedMessage[];
  pending: PendingMessage[];
  running: boolean;
  /** Waiting for a free slot of the Bot. */
  queued: boolean;
  inherited: ChatItem[];
  forkedFrom: MessagesPage["forked_from"];
  /** Events up to this seq are already included. */
  lastSeq: number;
  hasMore: boolean;
  nextBefore: number | null;
  /** Seq of the first answer that arrived after this device last left the thread; fixed at open. */
  unreadSeq: number | null;
};

export const emptyChat: ChatState = {
  items: [],
  queue: [],
  pending: [],
  running: false,
  queued: false,
  inherited: [],
  forkedFrom: null,
  lastSeq: 0,
  hasMore: false,
  nextBefore: null,
  unreadSeq: null,
};

export function fromPage(p: MessagesPage): ChatState {
  return {
    items: p.items,
    queue: p.queue,
    pending: [],
    running: p.running,
    queued: p.queued,
    inherited: p.inherited,
    forkedFrom: p.forked_from,
    lastSeq: p.last_seq,
    hasMore: p.has_more,
    nextBefore: p.next_before,
    unreadSeq: firstUnread(p.items, p.read_seq),
  };
}

/** Show a message at once, before the server has confirmed it. */
export function addPending(state: ChatState, m: PendingMessage): ChatState {
  const rest = state.pending.filter((p) => p.clientId !== m.clientId);
  return { ...state, pending: [...rest, m] };
}

/** The POST failed (`failed`) or is being tried again (`!failed`). */
export function setPendingFailed(
  state: ChatState,
  clientId: string,
  failed: boolean,
): ChatState {
  return {
    ...state,
    pending: state.pending.map((p) =>
      p.clientId === clientId ? { ...p, failed } : p,
    ),
  };
}

/** The POST succeeded; the event will normally have removed it already. */
export function dropPending(state: ChatState, clientId: string): ChatState {
  return {
    ...state,
    pending: state.pending.filter((p) => p.clientId !== clientId),
  };
}

/** Put an older page in front of what is shown. */
export function prepend(state: ChatState, p: MessagesPage): ChatState {
  const have = new Set(state.items.map((i) => i.seq));
  const older = p.items.filter((i) => !have.has(i.seq));
  return {
    ...state,
    items: [...older, ...state.items],
    hasMore: p.has_more,
    nextBefore: p.next_before,
  };
}

type Body = Record<string, unknown>;

/** The files an event body lists, if any. */
const filesOf = (b: Body): AttachmentInfo[] | undefined =>
  Array.isArray(b.attachments)
    ? (b.attachments as AttachmentInfo[])
    : undefined;

const str = (v: unknown) => (typeof v === "string" ? v : "");
const num = (v: unknown) => (typeof v === "number" ? v : null);

function mapTurn(
  items: ChatItem[],
  turn: number | null,
  f: (b: Extract<ChatItem, { kind: "bot" }>) => ChatItem,
): ChatItem[] {
  return items.map((i) => (i.kind === "bot" && i.turn_id === turn ? f(i) : i));
}

function switchNote(b: Body): string {
  const name = (side: unknown) => {
    const m = (side ?? {}) as Body;
    return str(m.label) || str(m.model) || "?";
  };
  return t("chat.status.switched", {
    to: name(b.to),
    from: name(b.from),
    reason: codedText(str(b.reason)),
  });
}

function turnEnded(
  item: Extract<ChatItem, { kind: "bot" }>,
  b: Body,
  seq: number,
): ChatItem {
  const reason = str(b.reason);
  const usage = (b.usage ?? {}) as Body;
  const status =
    reason === "failed"
      ? "failed"
      : reason === "stopped"
        ? "stopped"
        : reason === "interrupted"
          ? "interrupted"
          : "done";
  return {
    ...item,
    status,
    card: null,
    steps: closeSteps(item.steps),
    resume: resumeOf(b),
    end_seq: seq,
    duration_ms: num(b.duration_ms),
    input: num(usage.input),
    output: num(usage.output),
    model: str(b.model) || item.model,
    error:
      status === "failed"
        ? { kind: str(b.error_kind) || null, message: str(b.message) }
        : null,
  };
}

/**
 * Add the turn that starts. One that regenerates an answer takes its place;
 * the old answer (and its older versions) become its versions.
 */
function startTurn(
  items: ChatItem[],
  regenerates: number | null,
  started: BotItem,
): ChatItem[] {
  const at = items.findIndex(
    (i) => i.kind === "bot" && i.turn_id === regenerates,
  );
  const old = items[at];
  if (regenerates === null || old?.kind !== "bot") return [...items, started];
  const dropped = old.status === "failed" && old.text === "";
  const versions = [
    ...old.versions,
    ...(dropped ? [] : [{ ...old, versions: [] }]),
  ];
  return items.map((i, n) => (n === at ? { ...started, versions } : i));
}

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
        items: [
          ...state.items,
          {
            kind: "user",
            seq: ev.seq,
            at_ms: ev.at_ms,
            text: str(b.text),
            attachments: filesOf(b),
          },
        ],
      };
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

/** In a group round another member answers right after this turn, so the chat stays busy. */
function moreToCome(items: ChatItem[], turn: number | null): boolean {
  const t = items.find((i) => i.kind === "bot" && i.turn_id === turn);
  if (t?.kind !== "bot" || t.status === "stopped") return false;
  return t.nth !== null && t.total !== null && t.nth < t.total;
}

/** The answer being written now: who it is and where it stands in the round. */
export function nowAnswering(state: ChatState) {
  const last = [...state.items].reverse().find((i) => i.kind === "bot");
  if (
    last?.kind !== "bot" ||
    last.status !== "running" ||
    last.speaker === null
  )
    return null;
  return { speaker: last.speaker, nth: last.nth, total: last.total };
}

export type FaceMood = "idle" | "think" | "type" | "done" | "fail";

/** How the Bot's face looks above the input. */
export function moodOf(state: ChatState): FaceMood {
  const last = [...state.items].reverse().find((i) => i.kind === "bot");
  if (last?.kind !== "bot") return "idle";
  if (last.status === "running") return last.text === "" ? "think" : "type";
  if (last.status === "done") return "done";
  if (last.status === "failed") return "fail";
  return "idle";
}

export function metaLine(i: Extract<ChatItem, { kind: "bot" }>): string {
  const parts: string[] = [];
  if (i.model) parts.push(i.model);
  if (i.duration_ms !== null)
    parts.push(
      t("chat.status.seconds", { n: (i.duration_ms / 1000).toFixed(1) }),
    );
  const tokens = (i.input ?? 0) + (i.output ?? 0);
  if (tokens > 0) parts.push(t("chat.status.tokens", { n: tokens }));
  return parts.join(" · ");
}

/** The item a message or reply event belongs to: the last one starting at or before `seq`. */
export function itemFor(items: ChatItem[], seq: number): ChatItem | undefined {
  let found: ChatItem | undefined;
  for (const i of items) if (i.seq <= seq) found = i;
  return found;
}

/** Whether each reply opens with its member's face and name: the first of a run by the same member. */
export function speakerTags(items: ChatItem[]): boolean[] {
  return items.map((i, at) => {
    if (i.kind !== "bot" || i.speaker === null) return false;
    const before = items[at - 1];
    return !(before?.kind === "bot" && before.speaker === i.speaker);
  });
}

/** The text of the user's last message, for the up arrow in an empty box. */
export function lastUserText(items: ChatItem[], inherited: ChatItem[]): string {
  for (const list of [items, inherited])
    for (let i = list.length - 1; i >= 0; i--) {
      const it = list[i];
      if (it?.kind === "user") return it.text;
    }
  return "";
}
