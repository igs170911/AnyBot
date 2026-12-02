/** The shapes of a conversation as the server sends them. */

/** A file that went with a message (or waits to). */
export type AttachmentInfo = {
  id: string;
  name: string;
  bytes: number;
  image: boolean;
  mime: string;
};
export type TurnStatus = "running" | "done" | "stopped" | "failed";
/** One entry of a conversation, as the server projects it from events. */
export type ChatItem =
  | {
      kind: "user";
      seq: number;
      at_ms: number;
      text: string;
      attachments?: AttachmentInfo[];
    }
  | {
      kind: "bot";
      turn_id: number;
      seq: number;
      end_seq: number;
      at_ms: number;
      text: string;
      status: TurnStatus;
      interrupted: boolean;
      /** The service that answered (see Providers). */
      provider_id?: number | null;
      model: string | null;
      duration_ms: number | null;
      input: number | null;
      output: number | null;
      error: { kind: string | null; message: string } | null;
      notes: string[];
      /** The group member who answered, in a group chat. */
      speaker: number | null;
      /** Place in a group round: this answer's number and how many are planned. */
      nth: number | null;
      total: number | null;
      /** Earlier answers this one replaced (regenerated), oldest first. */
      versions: BotItem[];
      /** Emoji the person put on this answer, in the order added. */
      reactions: string[];
    }
  /** A line of the chat itself, e.g. the hand-off limit being reached. */
  | { kind: "notice"; seq: number; at_ms: number; text: string };
export type BotItem = Extract<ChatItem, { kind: "bot" }>;
export type QueuedMessage = {
  seq: number;
  at_ms: number;
  text: string;
  /** Sent with "interject now": it stops the turn and runs next. */
  now: boolean;
  attachments?: AttachmentInfo[];
};
export type MessagesPage = {
  items: ChatItem[];
  queue: QueuedMessage[];
  running: boolean;
  queued: boolean;
  has_more: boolean;
  next_before: number | null;
  last_seq: number;
  /** History copied from the thread this one was forked from. */
  inherited: ChatItem[];
  forked_from: { thread_id: number; title: string; seq: number } | null;
  /** How far this device had read this thread before it was opened. */
  read_seq: number;
};
export type ThreadState = "idle" | "running" | "queued" | "waiting";
export type ChatThread = {
  id: number;
  bot_id: number;
  title: string;
  title_custom: string | null;
  state: ThreadState;
  running: boolean;
  archived: boolean;
  updated_ms: number;
  forked_from: { thread_id: number; seq: number } | null;
  /** Only in lists. */
  unread?: boolean;
};
export type ThreadPage = { threads: ChatThread[]; next_before: string | null };
