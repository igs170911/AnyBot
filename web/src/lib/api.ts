import { splitSse } from "./postStream";

/** Thin typed helpers over fetch; the session cookie is same-origin. */

export class ApiError extends Error {
  readonly status: number;
  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

async function request<T>(
  method: string,
  path: string,
  body?: unknown,
): Promise<T> {
  let res: Response;
  try {
    res = await fetch(`/api${path}`, {
      method,
      credentials: "same-origin",
      headers:
        body === undefined ? undefined : { "Content-Type": "application/json" },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw new ApiError(0, "連不上伺服器");
  }
  const data: unknown = await res.json().catch(() => null);
  if (!res.ok) {
    const msg =
      typeof data === "object" && data !== null && "error" in data
        ? String((data as { error: unknown }).error)
        : `錯誤 ${res.status}`;
    throw new ApiError(res.status, msg);
  }
  return data as T;
}

export type AuthState = { password_set: boolean; logged_in: boolean };
export type SettingValue = { value: unknown; source: string };

export type ServerEvent = {
  seq: number;
  at_ms: number;
  kind: string;
  actor: string;
  body: unknown;
  client_id: string | null;
  thread_id: number | null;
  turn_id: number | null;
  bot_id: number | null;
};

export type {
  AttachmentInfo,
  BotItem,
  ChatItem,
  ChatThread,
  MessagesPage,
  QueuedMessage,
  ThreadPage,
  ThreadState,
  TurnStatus,
} from "./chatTypes";

import type {
  AttachmentInfo,
  ChatThread,
  MessagesPage,
  ThreadPage,
} from "./chatTypes";
export type SearchHit = {
  /** `title`: the thread's name matched, so there is no message to jump to. */
  kind: "title" | "message";
  bot_id: number;
  thread_id: number;
  thread_title: string;
  seq: number | null;
  snippet: string;
};

export type Face = { shape: string; accessory: string | null; color: string };
export type Bot = {
  id: number;
  name: string;
  description: string;
  instructions: string;
  face: Face;
  pinned: boolean;
  sort: number;
  /** The rail section it sits in; null for none. */
  group_id: number | null;
  deleted: boolean;
  /** `group` is a group chat: it has members and no model of its own. */
  kind: "bot" | "group";
  /** Group chat members in speaking order; empty for a Bot. */
  members: number[];
  /** Only in the list, when the Bot has any message. */
  last_active_ms?: number;
  last_line?: string;
};
export type BotModelRef = {
  provider_id: number;
  model: string;
  thinking: string;
};
export type BotModels = { main: BotModelRef | null; fallbacks: BotModelRef[] };
export type BotDetail = Bot & { models: BotModels };
export type BotPatch = Partial<
  Pick<
    Bot,
    "name" | "description" | "instructions" | "face" | "pinned" | "group_id"
  >
>;
export type Group = { id: number; name: string; sort: number };
export type BotTemplate = {
  id: string;
  label: string;
  description: string;
  face: Face;
};
/** A Bot setting as one Bot (or the shared default) sees it. */
export type BotSettings = Record<string, SettingValue>;

export type Locality = "local" | "lan" | "cloud";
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
  level: "C";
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
    const msg =
      typeof data === "object" && data !== null && "error" in data
        ? String((data as { error: unknown }).error)
        : `錯誤 ${res.status}`;
    throw new ApiError(res.status, msg);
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

/** State of https as `/api/system/https` reports it. */
export type HttpsStatus = {
  enabled: boolean;
  custom: boolean;
  addresses: string[];
  site_expires_ms: number | null;
  root_fingerprint_sha256: string | null;
};

export const api = {
  /** Which first-run step is next; `null` when set up. Needs no login. */
  setupStep: () =>
    request<{ step: 1 | 2 | 3 | null }>("GET", "/setup").then((r) => r.step),
  /** Base URLs of the Ollama services found on this machine and its network. */
  ollamaScan: () =>
    request<{ urls: string[] }>("POST", "/setup/ollama-scan").then(
      (r) => r.urls,
    ),
  authState: () => request<AuthState>("GET", "/auth/state"),
  setup: (password: string) =>
    request<{ device_id: string }>("POST", "/auth/setup", { password }),
  login: (password: string) =>
    request<{ device_id: string }>("POST", "/auth/login", { password }),
  logout: () => request<{ ok: boolean }>("POST", "/auth/logout"),
  getSetting: (key: string) =>
    request<SettingValue>("GET", `/settings/${encodeURIComponent(key)}`),
  putSetting: (key: string, value: unknown) =>
    request<SettingValue>("PUT", `/settings/${encodeURIComponent(key)}`, {
      value,
    }),
  bots: (deleted = false) =>
    request<{ bots: Bot[] }>(
      "GET",
      `/bots${deleted ? "?deleted=true" : ""}`,
    ).then((r) => r.bots),
  bot: (id: number) => request<BotDetail>("GET", `/bots/${id}`),
  groups: () =>
    request<{ groups: Group[] }>("GET", "/groups").then((r) => r.groups),
  createGroup: (name: string) => request<Group>("POST", "/groups", { name }),
  renameGroup: (id: number, name: string) =>
    request<Group>("PUT", `/groups/${id}`, { name }),
  moveGroup: (id: number, move: "up" | "down") =>
    request<{ groups: Group[] }>("PUT", `/groups/${id}`, { move }),
  deleteGroup: (id: number) =>
    request<{ ok: boolean }>("DELETE", `/groups/${id}`),
  botTemplates: () =>
    request<{ templates: BotTemplate[] }>("GET", "/bot-templates").then(
      (r) => r.templates,
    ),
  createBot: (name: string, template: string) =>
    request<BotDetail>("POST", "/bots", { name, template }),
  updateBot: (id: number, patch: BotPatch) =>
    request<BotDetail>("PUT", `/bots/${id}`, patch),
  deleteBot: (id: number) => request<{ ok: boolean }>("DELETE", `/bots/${id}`),
  /** A group chat with the first three Bots; the server refuses with fewer than two. */
  createGroupChat: () => request<BotDetail>("POST", "/bots", { kind: "group" }),
  setGroupMembers: (id: number, members: number[]) =>
    request<{ members: number[] }>("PUT", `/bots/${id}/members`, { members }),
  restoreBot: (id: number) => request<BotDetail>("POST", `/bots/${id}/restore`),
  setBotModels: (id: number, models: BotModels) =>
    request<BotModels>("PUT", `/bots/${id}/models`, models),
  /** `who` is a Bot id, or `default` for the settings shared by all Bots. */
  botSettings: (who: string) =>
    request<{ settings: BotSettings }>("GET", `/settings?bot=${who}`).then(
      (r) => r.settings,
    ),
  putBotSetting: (who: string, key: string, value: unknown) =>
    request<SettingValue>(
      "PUT",
      `/settings/${encodeURIComponent(key)}?bot=${who}`,
      { value },
    ),
  resetBotSetting: (who: string, key: string) =>
    request<SettingValue>(
      "DELETE",
      `/settings/${encodeURIComponent(key)}?bot=${who}`,
    ),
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
  testProvider: (id: number) =>
    request<TestResult>("POST", `/providers/${id}/test`),
  testAddress: (base_url: string, protocol: string, key?: string) =>
    request<TestResult>("POST", "/providers/test", {
      base_url,
      protocol,
      key,
    }),
  threadById: (id: number) => request<ChatThread>("GET", `/threads/${id}`),
  thread: (botId: number) =>
    request<ChatThread>("GET", `/bots/${botId}/thread`),
  messages: (threadId: number, before?: number) =>
    request<MessagesPage>(
      "GET",
      `/threads/${threadId}/messages${before === undefined ? "" : `?before=${before}`}`,
    ),
  sendMessage: (
    threadId: number,
    clientId: string,
    text: string,
    mode: "queue" | "now",
    attachments: string[] = [],
  ) =>
    request<{ seq: number; queued: boolean; duplicate: boolean }>(
      "POST",
      `/threads/${threadId}/messages`,
      { client_id: clientId, text, mode, attachments },
    ),
  /** Keep a file on the server; it is sent with the next message by its id. */
  uploadAttachment: async (file: File): Promise<AttachmentInfo> => {
    let res: Response;
    try {
      res = await fetch(
        `/api/attachments?name=${encodeURIComponent(file.name)}`,
        {
          method: "POST",
          credentials: "same-origin",
          headers: { "Content-Type": "application/octet-stream" },
          body: file,
        },
      );
    } catch {
      throw new ApiError(0, "連不上伺服器");
    }
    const data: unknown = await res.json().catch(() => null);
    if (!res.ok) {
      const msg =
        typeof data === "object" && data !== null && "error" in data
          ? String((data as { error: unknown }).error)
          : `錯誤 ${res.status}`;
      throw new ApiError(res.status, msg);
    }
    return data as AttachmentInfo;
  },
  threads: (
    botId: number,
    archived: boolean,
    before: string | null,
    limit: number,
  ) =>
    request<ThreadPage>(
      "GET",
      `/bots/${botId}/threads?archived=${archived}&limit=${limit}${before ? `&before=${before}` : ""}`,
    ),
  createThread: (botId: number) =>
    request<ChatThread>("POST", `/bots/${botId}/threads`, {}),
  updateThread: (id: number, patch: { title?: string; archived?: boolean }) =>
    request<ChatThread>("PUT", `/threads/${id}`, patch),
  deleteThread: (id: number) =>
    request<{ ok: boolean }>("DELETE", `/threads/${id}`),
  forkThread: (id: number, seq: number) =>
    request<ChatThread>("POST", `/threads/${id}/fork`, { seq }),
  draft: (id: number) =>
    request<{ text: string }>("GET", `/threads/${id}/draft`).then(
      (r) => r.text,
    ),
  saveDraft: (id: number, text: string) =>
    request<{ ok: boolean }>("PUT", `/threads/${id}/draft`, { text }),
  viewed: (id: number) =>
    request<{ ok: boolean }>("POST", `/threads/${id}/viewed`, {}),
  /** Put an emoji on the answer that starts at `seq`, or take it off. */
  react: (id: number, seq: number, emoji: string, on: boolean) =>
    request<{ ok: boolean }>("POST", `/threads/${id}/reactions`, {
      seq,
      emoji,
      on,
    }),
  markRead: (id: number, seq: number) =>
    request<{ ok: boolean }>("POST", `/threads/${id}/read`, { seq }),
  /** Names and messages containing `q`; of one Bot, or of all when `bot` is missing. */
  search: (q: string, bot?: number) =>
    request<{ results: SearchHit[] }>(
      "GET",
      `/search?q=${encodeURIComponent(q)}${bot === undefined ? "" : `&bot=${bot}`}`,
    ).then((r) => r.results),
  eventsTail: () => request<{ seq: number }>("GET", "/events/tail"),
  stopThread: (threadId: number) =>
    request<{ stopped: boolean; returned: string[] }>(
      "POST",
      `/threads/${threadId}/stop`,
    ),
  /** `fallback`: start with the Bot's first fallback model. */
  regenerate: (threadId: number, fallback = false) =>
    request<{ ok: boolean }>(
      "POST",
      `/threads/${threadId}/regenerate${fallback ? "?fallback=true" : ""}`,
    ),
  resend: (threadId: number, fallback = false) =>
    request<{ ok: boolean }>(
      "POST",
      `/threads/${threadId}/resend${fallback ? "?fallback=true" : ""}`,
    ),
  cancelQueued: (threadId: number, seq: number) =>
    request<{ ok: boolean }>(
      "POST",
      `/threads/${threadId}/queue/${seq}/cancel`,
    ),
  promoteQueued: (threadId: number, seq: number) =>
    request<{ ok: boolean }>("POST", `/threads/${threadId}/queue/${seq}/now`),
  httpsStatus: () => request<HttpsStatus>("GET", "/system/https"),
  setHttps: (enabled: boolean) =>
    request<HttpsStatus>("PUT", "/system/https", { enabled }),
  uploadCert: (cert_pem: string, key_pem: string) =>
    request<HttpsStatus>("POST", "/system/https/custom", {
      cert_pem,
      key_pem,
    }),
  dropCert: () => request<HttpsStatus>("DELETE", "/system/https/custom"),
  testEvent: (clientId: string, text: string) =>
    request<{ seq: number }>("POST", "/test-event", {
      client_id: clientId,
      text,
    }),
};
