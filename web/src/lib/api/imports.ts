import { request } from "../request";

/** Something of the old folder that is left behind, and the code of why. */
export type ImportLeft = { name: string; bytes: number; why: string };

/** What an import of a folder would bring (FR-mig-4); counts only. */
export type ImportPreview = {
  folder: string;
  screen_end: string | null;
  key_found: boolean;
  bots: number;
  groups: number;
  providers: number;
  keys: number;
  keys_locked: string[];
  threads: number;
  messages: number;
  memories: number;
  skills: number;
  vault: number;
  vault_locked: boolean;
  pages: number;
  orphan_pages: number;
  mcp: number;
  other: { kind: string; count: number }[];
  rules: number;
  permission_switches: string[];
  chatgpt: boolean;
  skipped: ImportLeft[];
  /** Brought by an earlier import of the same folder, by kind. */
  already: Record<string, number>;
};

/** What an import did (FR-mig-8). */
export type ImportReport = {
  counts: Record<string, number>;
  already: Record<string, number>;
  keys_locked: string[];
  reused: string[];
  unknown_services: string[];
  skills_pending: { id: number; name: string }[];
  skills_refused: { name: string; code: string }[];
  secrets_refused: { name: string; code: string }[];
  rules: number;
  switches: string[];
  relogin: boolean;
  chatgpt: boolean;
  groups: number;
  left: ImportLeft[];
  files: { id: string; name: string }[];
};

/** How the running import does. */
export type ImportProgress = {
  batch: number;
  state: "running" | "done" | "failed";
  step: string;
  done: number;
  total: number;
  why: string | null;
};

export type ImportBatch = {
  id: number;
  source: string;
  started_ms: number;
  finished_ms: number | null;
  state: "running" | "done" | "failed" | "undone";
  report: ImportReport | Record<string, never>;
};

export type ImportOverview = {
  /** The old folder of this computer, when there is one. */
  found: string | null;
  progress: ImportProgress | null;
  batches: ImportBatch[];
};

export const importsApi = {
  importOverview: () => request<ImportOverview>("GET", "/import"),
  importPreview: (path: string) =>
    request<ImportPreview>("POST", "/import/preview", { path }),
  importStart: (path: string) =>
    request<{ ok: boolean }>("POST", "/import", { path }),
  importUndo: (id: number) =>
    request<{ removed: number }>("POST", `/import/${id}/undo`),
};
