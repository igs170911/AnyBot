import { request } from "../request";

/** One logged change of a Bot or of the system settings. */
export type Change = {
  seq: number;
  at_ms: number;
  actor: string;
  kind: "setting" | "field" | "models";
  key: string;
  /** The setting's name in the interface language (settings only). */
  label?: string;
  before: unknown;
  after: unknown;
  restorable: boolean;
};

export const historyApi = {
  botHistory: (id: number) =>
    request<{ changes: Change[] }>("GET", `/history/bot/${id}`).then(
      (r) => r.changes,
    ),
  systemHistory: () =>
    request<{ changes: Change[] }>("GET", "/history/system").then(
      (r) => r.changes,
    ),
  /** Put one change back; `key` picks the field when an event held several. */
  revertChange: (seq: number, key?: string) =>
    request<{ ok: boolean }>(
      "POST",
      `/history/${seq}/revert${key ? `?key=${encodeURIComponent(key)}` : ""}`,
    ),
};
