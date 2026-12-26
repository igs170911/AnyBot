/** The calls for the agent loop's cards and the length of a conversation. */
import { request } from "./request";

/** The answer to a card: step limit, stuck, or the Bot's question. */
export type Decision =
  | { decision: "continue" }
  | { decision: "stop" }
  | { decision: "method"; index: number }
  | { decision: "teach"; text: string }
  | { decision: "answer"; text: string };

/** The 「對話長度」 bar. */
export type ContextInfo = {
  tokens: number;
  window: number;
  percent: number;
  start_pct: number;
  stop_pct: number;
  /** Where it really is too long for the model. */
  full_pct: number;
  /** An external agent said the numbers, and tidies its conversation itself. */
  own: boolean;
  summarized: boolean;
};

export const loopApi = {
  decide: (threadId: number, d: Decision) =>
    request<{ ok: boolean }>("POST", `/threads/${threadId}/decide`, d),
  resume: (threadId: number) =>
    request<{ ok: boolean }>("POST", `/threads/${threadId}/resume`, {}),
  summarize: (threadId: number) =>
    request<{ ok: boolean }>("POST", `/threads/${threadId}/summarize`, {}),
  /** `tag` only tells one reading from the next. */
  context: (threadId: number, tag = "") =>
    request<ContextInfo>(
      "GET",
      `/threads/${threadId}/context?r=${encodeURIComponent(tag)}`,
    ),
};
