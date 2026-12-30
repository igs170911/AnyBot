/**
 * The shapes of a conversation as the server sends them. The chat API's
 * types are generated from Rust (`lib/generated/`, `make gen-types`); the
 * ones here are built as JSON by the server, not from a Rust struct.
 */
import type { ChatItem } from "./generated/api";
import type { GateAskedBody } from "./generated/events";

export type {
  AskedBy,
  ChatItem,
  ForkInfo,
  LoopCard,
  MessagesPage,
  QueuedMessage,
  ResumeTool,
  StepLine,
  TurnError,
  TurnStatus,
} from "./generated/api";

/** A file that went with a message (or waits to). */
export type AttachmentInfo = {
  id: string;
  name: string;
  bytes: number;
  image: boolean;
  mime: string;
};
/** One chunk of memory that came with a message, and why it was found (FR-mem-29). */
export type MemoryUse = {
  note_id: number;
  title: string;
  chunk_id: number;
  heading: string;
  text: string;
  /** Place among the chunks found (1 is best). */
  place: number;
  score: number;
  /** Place in the full-text list; null when it came along a link. */
  text_rank: number | null;
  /** Share of the message's words the chunk holds (0 to 1). */
  coverage: number;
  /** Place in the list by meaning; null when not in it (or before #137). */
  vec_rank?: number | null;
  /** Cosine with the message (0 to 1). */
  similarity?: number;
  /** Title of the note whose link led here. */
  via: string | null;
  pinned: boolean;
  recent: boolean;
  stale: boolean;
};
/** One note the background tidying wrote after a conversation (FR-mem-27). */
export type MarginNote = {
  note_id: number;
  title: string;
  /** `rule`: a candidate rule the tidying found; `note_id` is the rule and `text` why.
   * `skill`: a skill learned from a finished job (M4-29), already in the library; `note_id` is the skill, `title` its name, `before` the version 「not this」 goes back to.
   * `skill_propose`: a repair proposal for a non-Bot skill waiting on a pending confirmation card (`note_id` is the pending id). */
  action:
    | "add"
    | "append"
    | "update"
    | "stale"
    | "rule"
    | "skill"
    | "skill_propose";
  /** The version it made; null when none. */
  version: number | null;
  /** The version before (what 「撤銷」 goes back to); null for a new note. */
  before: number | null;
  /** What was written. */
  text: string;
};
/** How one tool call of a turn stands. */
export type ToolState =
  | "waiting"
  | "running"
  | "done"
  | "failed"
  | "denied"
  | "stopped"
  | "unknown";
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
/** A file the Bot handed over with send_file, or a screenshot it put in the chat (`shown`). */
export type FileDetail = {
  kind: "file";
  shown?: boolean;
  file: {
    id: string;
    name: string;
    bytes: number;
    mime: string;
    kind: string;
    sha256: string;
  };
};
/** The skill a use_skill call read: its page opens from the step line. */
export type SkillDetail = { kind: "skill"; skill_id: number; skill: string };
/** The draft a save_skill call made: it waits for the user's confirm card. */
export type SkillSaveDetail = {
  kind: "skill_save";
  pending_id: number;
  skill: string;
};
/** The Bot an ask_bot call asked, and the conversation it opened there. */
export type AskedBotDetail = {
  kind: "asked_bot";
  bot_id: number;
  thread_id: number;
  /** The Bot asked itself, in the same project: only to find out, or to change files in a copy. */
  helper?: "look" | "work";
  /** The question's message in that conversation. */
  seq?: number;
};
/** The rule a propose_rule call made: a candidate that waits for the user's yes. */
export type RuleProposeDetail = {
  kind: "rule_propose";
  rule_id: number;
  why: string;
};
/** The workflow a workflow call made or changed, and whether it runs on a schedule (FR-sch-19). */
export type FlowDetail = { kind: "flow"; flow_id: number; scheduled: boolean };
/** A call of a tool with a screen (MCP Apps): the chat draws the screen under the answer from this. */
export type McpAppDetail = {
  kind: "mcp_app";
  server_id: number;
  server: string;
  /** The server's own name of the tool. */
  tool: string;
  resource_uri: string;
  args: Record<string, unknown>;
  /** The `tools/call` result for the screen; null when the call never got one. */
  result: Record<string, unknown> | null;
  /** A picture of the result, kept as a file. */
  picture?: FileDetail;
};
export type StepDetail =
  | McpAppDetail
  | AskedBotDetail
  | FlowDetail
  | DiffDetail
  | FileDetail
  | SkillDetail
  | SkillSaveDetail
  | RuleProposeDetail;
/** What the permission gate asks about, as its `gate.asked` event says. */
export type ApprovalCardData = { kind: "approve" } & GateAskedBody;
export type BotItem = Extract<ChatItem, { kind: "bot" }>;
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
  /** The project folder it works in (「寫程式」); null: the Bot's own work folder. */
  project: string | null;
  /** Only in lists. */
  unread?: boolean;
  /** Only in lists: the last thing asked did not get done, and it was not looked at yet. */
  failed?: boolean;
  /** Only in the list of projects: it works in a copy of the project of its own. */
  own?: boolean;
};
export type ThreadPage = { threads: ChatThread[]; next_before: string | null };
