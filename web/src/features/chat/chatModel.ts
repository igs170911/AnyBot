import { t } from "../../i18n";
import type {
  AttachmentInfo,
  ChatItem,
  MessagesPage,
  QueuedMessage,
} from "../../lib/api";
import { firstUnread } from "./reactionState";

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
  /** Live voice chat message (keeps memory, skips tools). */
  voice?: boolean;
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

/** What the chat view shows, kept up to date from the event stream. */
export type ChatState = {
  items: ChatItem[];
  queue: QueuedMessage[];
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
  /** Latest work notes Markdown from `work.notes` events (used for /plan and /goal UI). */
  workNotes: string;
};

export const emptyChat: ChatState = {
  items: [],
  queue: [],
  running: false,
  queued: false,
  inherited: [],
  forkedFrom: null,
  lastSeq: 0,
  hasMore: false,
  nextBefore: null,
  unreadSeq: null,
  workNotes: "",
};

export function fromPage(p: MessagesPage): ChatState {
  return {
    items: p.items,
    queue: p.queue,
    running: p.running,
    queued: p.queued,
    inherited: p.inherited,
    forkedFrom: p.forked_from,
    lastSeq: p.last_seq,
    hasMore: p.has_more,
    nextBefore: p.next_before,
    unreadSeq: firstUnread(p.items, p.read_seq),
    workNotes: p.work_notes ?? "",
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
