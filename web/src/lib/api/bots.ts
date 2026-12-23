import type { FaceData } from "../../avatar/face";
import { request } from "../request";

export type Face = FaceData;
/** Strongest first: a card waits, the last thing asked did not get done, a new reply, at work. */
export type BotNeed = "waiting" | "failed" | "unread" | "running";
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
  /** Only for a deleted Bot: when it is removed for good. */
  purge_at_ms?: number | null;
  /** `group` is a group chat: it has members and no model of its own. */
  kind: "bot" | "group";
  /** Group chat members in speaking order; empty for a Bot. */
  members: number[];
  /** Only in the list, when the Bot has any message. */
  last_active_ms?: number;
  last_line?: string;
  /** Only in the list: the conversation that needs the person most, and why. */
  state?: { need: BotNeed; thread_id: number };
};
export type BotModelRef = {
  provider_id: number;
  model: string;
  thinking: string;
};
export type BotModels = { main: BotModelRef | null; fallbacks: BotModelRef[] };
/** `threads` is how many conversations the Bot has (what deleting it takes along). */
export type BotDetail = Bot & { models: BotModels; threads: number };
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

export const botsApi = {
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
  /** A group chat; without `members` it takes the first three Bots (the server refuses fewer than two). */
  createGroupChat: (name?: string, members?: number[]) =>
    request<BotDetail>("POST", "/bots", { kind: "group", name, members }),
  setGroupMembers: (id: number, members: number[]) =>
    request<{ members: number[] }>("PUT", `/bots/${id}/members`, { members }),
  copyBot: (id: number) => request<BotDetail>("POST", `/bots/${id}/copy`),
  /** The content of the .anybot file; secrets, chats and memory are not in it. */
  exportBot: (id: number) => request<unknown>("GET", `/bots/${id}/export`),
  importBot: (pack: unknown) =>
    request<BotDetail>("POST", "/bots/import", pack),
  /** Stop every turn and background command of the Bot. */
  stopBot: (id: number) =>
    request<{ turns: number; commands: number }>("POST", `/bots/${id}/stop`),
  restoreBot: (id: number) => request<BotDetail>("POST", `/bots/${id}/restore`),
  setBotModels: (id: number, models: BotModels) =>
    request<BotModels>("PUT", `/bots/${id}/models`, models),
};
