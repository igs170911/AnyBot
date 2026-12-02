/** The shapes of a conversation as the server sends them. */

/** A file that went with a message (or waits to). */
export type AttachmentInfo = {
  id: string;
  name: string;
  bytes: number;
  image: boolean;
  mime: string;
};
export type TurnStatus =
  | "running"
  | "done"
  | "stopped"
  | "failed"
  | "interrupted";
/** How one tool call of a turn stands. */
export type ToolState =
  | "waiting"
  | "running"
  | "done"
  | "failed"
  | "denied"
  | "stopped";
/** What a step shows besides its text: the diff of an edit. */
export type DiffDetail = {
  kind: "diff";
  path: string;
  created: boolean;
  added: number;
  removed: number;
  diff: string;
  cut: boolean;
};
/** A file the Bot handed over with send_file. */
export type FileDetail = {
  kind: "file";
  file: {
    id: string;
    name: string;
    bytes: number;
    mime: string;
    kind: string;
    sha256: string;
  };
};
export type StepDetail = DiffDetail | FileDetail;
/** One tool the Bot called: a line under 「顯示步驟」. */
export type StepLine = {
  id: string;
  name: string;
  args: unknown;
  state: ToolState;
  result: string | null;
  /** How the approval card of this call was answered, if there was one. */
  decision?: string | null;
  /** The output so far, while a command is still running. */
  live?: string | null;
  detail?: StepDetail | null;
  duration_ms: number | null;
  seq: number;
};

/** What the permission gate asks about, as its `gate.asked` event says. */
export type ApprovalCardData = {
  kind: "approve";
  id: string;
  thread_id: number;
  tool: string;
  machine: string;
  mode: string;
  why: string;
  unreadable: string | null;
  rule: {
    id: number;
    category: string;
    action: string;
    target: string;
    note: string;
  } | null;
  shown: string;
  actions: {
    category: string;
    action: string;
    target: string;
    outcome: string;
  }[];
  drafts: {
    category: string;
    action: string;
    target: string;
    machine: string;
  }[];
  deadline_ms: number;
  /** False when saving an allow rule could not stop the next card (#294). */
  allow_always?: boolean;
};
/** A card the turn waits at. */
export type LoopCard =
  | ApprovalCardData
  | { kind: "limit"; steps: number; limit: number }
  | {
      kind: "stuck";
      reason: string;
      summary: string;
      tried: string;
      why: string;
      methods: string[];
      need: string;
    }
  /** The Bot asks the user a question (`ask_user`). */
  | {
      kind: "ask";
      id: string;
      question: string;
      choices: string[];
      deadline_ms: number;
    };
/** A tool of an interrupted turn that did not finish. */
export type ResumeTool = { name: string; state: "maybe" | "not_run" | "done" };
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
      /** The tools called, in order. */
      steps?: StepLine[];
      /** The card the turn waits at, if it does. */
      card?: LoopCard | null;
      /** The tools of an interrupted turn. */
      resume?: ResumeTool[];
    }
  /** Everything before this was summarised. */
  | { kind: "summary"; seq: number; at_ms: number; text: string }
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
