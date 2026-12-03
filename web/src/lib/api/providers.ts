import { errorText } from "../apiError";
import { splitSse } from "../postStream";
import { ApiError, request } from "../request";

export type Locality = "local" | "lan" | "cloud";
/** A: its files and terminal go through AnyBot; B: it uses AnyBot's tools; C: chat only. */
export type AgentLevel = "A" | "B" | "C";

export type Provider = {
  id: number;
  name: string;
  protocol: "openai" | "anthropic" | "acp";
  base_url: string;
  /** `agent` is an external agent started as a program on the host. */
  mode: "api" | "agent";
  agent_kind: string | null;
  /** The start command the user changed; null means the default. */
  launch: string | null;
  /** What the last test of an agent found. */
  test_state: "ok" | "missing" | "login" | "error" | null;
  /** Why the last test failed; null after a pass. */
  test_message: string | null;
  /** What an external agent can do with AnyBot (A, B or C), once it passed a test. */
  level: AgentLevel | null;
  /** The command that is run, for an external agent. */
  command: string | null;
  /** What to run on the host to sign in, for an external agent. */
  login: string | null;
  locality: Locality;
  models: string[];
  model_count: number;
  last_test_ok: boolean | null;
  has_key: boolean;
  /** The allowance an external agent reported, as last asked for. */
  plan: Plan | null;
};
export type PlanRow = {
  label: string;
  /** Null when the agent gave no percentage, only its state. */
  used_percent: number | null;
  resets_at_ms: number | null;
  /** The reset as the agent worded it, when it gave no exact time. */
  reset_text: string | null;
  severity: "normal" | "warning" | "critical" | string | null;
};
export type Plan = {
  rows: PlanRow[];
  /** The agent's own words, kept when no row could be read. */
  text: string | null;
  at_ms: number;
};
export type WeekUse = {
  model: string;
  calls: number;
  input: number;
  output: number;
};
export type Usage = {
  plan: Plan | null;
  plan_supported: boolean;
  week: WeekUse[];
};
export type ProviderInput = {
  name: string;
  protocol: string;
  base_url: string;
  /** New key; empty or missing leaves the stored key alone. */
  key?: string;
  /** Forget the stored key. */
  clear_key?: boolean;
};
export type ProviderTemplate = ProviderInput;
export type AgentTemplate = {
  kind: string;
  name: string;
  command: string;
  /** The agent's own program, looked up on the host. */
  program: string;
  login: string;
  /** The first start downloads an adapter. */
  downloads: boolean;
  /** The agent's own program is on the host. */
  installed: boolean;
};
export type AgentInput = {
  mode: "agent";
  agent_kind: string;
  name?: string;
  launch?: string;
};
/** The test button of an external agent. */
export type AgentTest = {
  state: "missing" | "login" | "ok" | "error";
  level: AgentLevel;
  agent: string | null;
  message: string;
};
export type TestResult =
  | { ok: true; models: string[] }
  | { ok: false; error: { kind: string; message: string } };

/** One event of a model answer, as the server streams it. */
export type ModelEvent =
  | { type: "text_delta" | "thinking_delta"; text: string }
  | { type: "tool_call"; id: string; name: string; args_json: string }
  | { type: "usage"; input: number; output: number }
  | { type: "done"; reason: string }
  | { type: "error"; kind: string; message: string };

/** Ask one question; `onEvent` is called as each event arrives. */
export async function tryAsk(
  id: number,
  model: string,
  text: string,
  onEvent: (e: ModelEvent) => void,
  signal?: AbortSignal,
): Promise<void> {
  const res = await fetch(`/api/providers/${id}/try`, {
    method: "POST",
    credentials: "same-origin",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ model, text }),
    signal,
  });
  if (!res.ok || !res.body) {
    const data: unknown = await res.json().catch(() => null);
    throw new ApiError(res.status, errorText(res.status, data));
  }
  const reader = res.body.getReader();
  const decoder = new TextDecoder();
  let rest = "";
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    const parsed = splitSse(rest + decoder.decode(value, { stream: true }));
    rest = parsed.rest;
    for (const d of parsed.data) onEvent(JSON.parse(d) as ModelEvent);
  }
}

export const providersApi = {
  providers: () =>
    request<{ providers: Provider[] }>("GET", "/providers").then(
      (r) => r.providers,
    ),
  providerTemplates: () =>
    request<{ templates: ProviderTemplate[] }>(
      "GET",
      "/providers/templates",
    ).then((r) => r.templates),
  agentTemplates: () =>
    request<{ agents: AgentTemplate[] }>("GET", "/providers/templates").then(
      (r) => r.agents,
    ),
  addProvider: (p: ProviderInput) => request<Provider>("POST", "/providers", p),
  addAgent: (p: AgentInput) => request<Provider>("POST", "/providers", p),
  usage: (id: number, sinceMs: number) =>
    request<Usage>("GET", `/providers/${id}/usage?since_ms=${sinceMs}`),
  refreshUsage: (id: number, sinceMs: number) =>
    request<Usage>(
      "POST",
      `/providers/${id}/usage/refresh?since_ms=${sinceMs}`,
    ),
  testAgent: (id: number) =>
    request<AgentTest>("POST", `/providers/${id}/test`),
  updateProvider: (id: number, p: ProviderInput) =>
    request<Provider>("PUT", `/providers/${id}`, p),
  deleteProvider: (id: number) =>
    request<{ ok: boolean }>("DELETE", `/providers/${id}`),
  restoreProvider: (id: number) =>
    request<Provider>("POST", `/providers/${id}/restore`),
  testProvider: (id: number) =>
    request<TestResult>("POST", `/providers/${id}/test`),
  testAddress: (base_url: string, protocol: string, key?: string) =>
    request<TestResult>("POST", "/providers/test", {
      base_url,
      protocol,
      key,
    }),
};
