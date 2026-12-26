import type { LoopCard } from "../chatTypes";
import { request } from "../request";
import type { RunState } from "./flowRuns";

/** One conversation on the 「現在」 page, by the last thing asked in it. */
export type NowThread = {
  thread_id: number;
  bot_id: number;
  /** Empty until the conversation has one. */
  title: string;
  /** The start of what was asked. */
  text: string;
  status: "waiting" | "running" | "done" | "failed" | "interrupted";
  started_ms: number;
  last_ms: number;
  ended_ms: number | null;
  steps: number;
  /** Running with no sign of life for a long time. */
  stuck: boolean;
  /** This device has not looked at how it ended. */
  unseen: boolean;
  /** What the Bot said last, in one line. */
  line: string;
  error: {
    kind: string | null;
    message: string;
    provider_id: number | null;
  } | null;
  /** The project folder it works in (「寫程式」). */
  project: string | null;
};

/** Work that is written down but not begun: a conversation whose words are still its draft. */
export type NowTodo = {
  thread_id: number;
  bot_id: number;
  /** Empty until something was asked in it. */
  title: string;
  /** The draft: sending it begins the work. */
  text: string;
  changed_ms: number;
  /** The person stopped it and put it back: it has a history. */
  begun: boolean;
  project: string | null;
};

/** One that waits, with the card to answer (null when the chat has none to show). */
export type NowWaiting = NowThread & {
  ask: { turn_id: number; speaker: number | null; card: LoopCard } | null;
};

/** A workflow run that goes nowhere until the person says so. */
export type NowFlow = {
  run_id: number;
  flow_id: number;
  name: string;
  state: Extract<RunState, "waiting" | "interrupted">;
  prompt: string;
  since_ms: number;
};

export type Now = {
  todo: NowTodo[];
  waiting: NowWaiting[];
  flows: NowFlow[];
  running: NowThread[];
  recent: NowThread[];
};

export const nowApi = { now: () => request<Now>("GET", "/now") };
