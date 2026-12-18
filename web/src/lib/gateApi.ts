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
  /** `before` is the permission gate; the others are rules about text (09-2). */
  phase: Phase;
  how: string;
  replace: string;
  status: "active" | "candidate" | "dismissed";
  version: number;
  can_restore: boolean;
  cases: string[];
};

export type Phase = "message" | "before" | "after" | "reply";

/** The editable part of a rule. */
export type RuleDraft = {
  category: string;
  action: string;
  target: string;
  machine: string;
  result: string;
  note: string;
  enabled: boolean;
  phase?: Phase;
  how?: string;
  replace?: string;
  status?: GateRule["status"];
  cases?: string[];
};

/** What the rules of a moment made of a sample text. */
export type TriedText = {
  text: string;
  hits: { rule: number; how: string; from: string | null; to: string | null }[];
  retry: number | null;
  ask: number | null;
  flags: number[];
  errors: { rule: number; error: string }[];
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

export type CapabilityId = "files" | "browser" | "screen" | "manage";
export type CapabilityLevel =
  | "off"
  | "read"
  | "workspace"
  | "develop"
  | "interact"
  | "look"
  | "operate"
  | "on";
export type CapabilityMismatch =
  | "tool_on_no_rules"
  | "delete_blocked_by_wildcard_ask";

export type CapabilityState = {
  id: CapabilityId;
  setting_key: string;
  tool_enabled: boolean;
  level: CapabilityLevel;
  levels: CapabilityLevel[];
  allow_rules: number;
  aligned: boolean;
  mismatch: CapabilityMismatch | null;
};

export const gateApi = {
  /** The Bots in allow-all mode now. */
  open: () =>
    request<{ bots: { id: number; name: string }[] }>("GET", "/gate/open").then(
      (r) => r.bots,
    ),
  capabilities: (bot: number) =>
    request<{ capabilities: CapabilityState[] }>(
      "GET",
      `/gate/capabilities?bot=${bot}`,
    ),
  setCapability: (
    bot: number,
    capability: CapabilityId,
    level: CapabilityLevel,
  ) =>
    request<{ capabilities: CapabilityState[] }>("PUT", "/gate/capabilities", {
      bot,
      capability,
      level,
    }),
  rules: (bot: number) =>
    request<{ rules: GateRule[] }>("GET", `/gate/rules?bot=${bot}`),
  add: (bot: number, r: RuleDraft) =>
    request<GateRule>("POST", `/gate/rules?bot=${bot}`, r),
  update: (id: number, r: RuleDraft) =>
    request<GateRule>("PUT", `/gate/rules/${id}`, r),
  remove: (id: number) =>
    request<{ ok: boolean }>("DELETE", `/gate/rules/${id}`),
  rule: (id: number) => request<GateRule>("GET", `/gate/rules/${id}/one`),
  accept: (id: number) =>
    request<GateRule>("POST", `/gate/rules/${id}/accept`, {}),
  dismiss: (id: number) =>
    request<GateRule>("POST", `/gate/rules/${id}/dismiss`, {}),
  restore: (id: number) =>
    request<GateRule>("POST", `/gate/rules/${id}/restore`, {}),
  tryText: (bot: number, phase: Phase, text: string, user = "") =>
    request<TriedText>("POST", "/gate/try_text", { bot, phase, text, user }),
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
