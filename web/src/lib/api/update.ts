import { request } from "../request";

/** What the update source said at the last check (`update.checked`). */
export type UpdateCheck = {
  at_ms: number;
  latest?: string;
  date?: string;
  /** What changed, Markdown by language (`zh-TW`, `en`). */
  notes?: Record<string, string>;
  /** Why it could not be asked: an `err.*` code and its detail. */
  error?: string;
  detail?: string;
  auto: boolean;
};

/** How the last update went (`update.done` / `update.failed`). */
export type UpdateResult = {
  at_ms: number;
  kind: "update.done" | "update.failed";
  from: string;
  to: string;
  why?: string;
};

/** The update card (FR-set-26), as `/api/system/update` reports it. */
export type UpdateStatus = {
  current: string;
  package?: string | null;
  source_set: boolean;
  auto_check: boolean;
  checked: UpdateCheck | null;
  available: boolean;
  last: UpdateResult | null;
};

export const updateApi = {
  updateStatus: () => request<UpdateStatus>("GET", "/system/update"),
  /** Ask the update source now. */
  checkUpdate: () => request<UpdateStatus>("POST", "/system/update/check"),
  /** Back up, put the new version in place, start again as it. */
  installUpdate: () =>
    request<{ restarting: boolean; to: string; package?: string }>(
      "POST",
      "/system/update/install",
    ),
};
