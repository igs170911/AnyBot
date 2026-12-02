/** The permission gate's calls: rules, the 「試試看」 box, answers to approval cards. */
import { request } from "./request";

export type GateRule = {
  id: number;
  bot_id: number;
  category: string;
  action: string;
  target: string;
  machine: string;
  result: "block" | "ask" | "allow";
  note: string;
  enabled: boolean;
  hits: number;
  last_hit_ms: number | null;
};

/** The editable part of a rule. */
export type RuleDraft = {
  category: string;
  action: string;
  target: string;
  machine: string;
  result: string;
  note: string;
  enabled: boolean;
};

/** One thing a call does, and what the rules said about it. */
export type TriedAction = {
  category: string;
  action: string;
  target: string;
  outcome: "block" | "ask" | "allow";
  rule: GateRule | null;
};

export type Tried = {
  outcome: "block" | "ask" | "allow";
  why: string;
  mode: string;
  rule: GateRule | null;
  results: TriedAction[];
  unreadable: string | null;
};

/** What a card asks to save: category, action, target, machine. */
export type CardRule = {
  category: string;
  action: string;
  target: string;
  machine: string;
};

export type CardChoice =
  | "allow_once"
  | "allow_always"
  | "deny_once"
  | "deny_always";

export const gateApi = {
  /** The Bots in allow-all mode now. */
  open: () =>
    request<{ bots: { id: number; name: string }[] }>("GET", "/gate/open").then(
      (r) => r.bots,
    ),
  rules: (bot: number) =>
    request<{ rules: GateRule[] }>("GET", `/gate/rules?bot=${bot}`),
  add: (bot: number, r: RuleDraft) =>
    request<GateRule>("POST", `/gate/rules?bot=${bot}`, r),
  update: (id: number, r: RuleDraft) =>
    request<GateRule>("PUT", `/gate/rules/${id}`, r),
  remove: (id: number) =>
    request<{ ok: boolean }>("DELETE", `/gate/rules/${id}`),
  tryIt: (bot: number, category: string, action: string, text: string) =>
    request<Tried>("POST", "/gate/try", { bot, category, action, text }),
  answer: (
    thread_id: number,
    turn_id: number,
    call_id: string,
    choice: CardChoice,
    rules: CardRule[],
  ) =>
    request<{ ok: boolean }>("POST", "/gate/answer", {
      thread_id,
      turn_id,
      call_id,
      choice,
      rules,
    }),
};
