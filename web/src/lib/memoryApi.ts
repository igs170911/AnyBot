import { request } from "./request";

export type NoteKind = "person" | "project" | "topic" | "journal";
export type NoteScope = "bot" | "all";

/** A note as the list shows it. */
export type NoteSummary = {
  id: number;
  title: string;
  kind: NoteKind;
  scope: NoteScope;
  owner_bot: number | null;
  /** Who wrote it first: the person, a Bot's tool, or the tidying. */
  by: string;
  pinned: boolean;
  uses: number;
  used_ms: number | null;
  created_ms: number;
  updated_ms: number;
  deleted_ms: number | null;
  chunks: number;
  preview: string;
};

export type MemoryStats = {
  notes: number;
  chunks: number;
  pinned: number;
  deleted: number;
  pinned_tokens: number;
  pinned_budget: number;
};

export type MemoryFilter = {
  kind: string;
  /** "any", "bot" or "all"; filtered here, the server does not. */
  scope: string;
  by: string;
  /** "all" | "pinned" | "deleted" */
  show: string;
  q: string;
};

export const NO_MEMORY_FILTER: MemoryFilter = {
  kind: "all",
  scope: "any",
  by: "all",
  show: "all",
  q: "",
};

export type MemoryList = { stats: MemoryStats; notes: NoteSummary[] };

export type ChunkSource = { seq: number; thread_id: number; bot_id: number };

export type NoteChunk = {
  id: number;
  idx: number;
  heading: string;
  body: string;
  stale: boolean;
  sources: ChunkSource[];
};

export type DiffLine = { op: "=" | "+" | "-"; text: string };

export type NoteVersion = {
  id: number;
  body: string;
  author: string;
  message_seq: number | null;
  created_ms: number;
  diff: DiffLine[];
};

export type NoteDetail = {
  note: NoteSummary & { body: string };
  chunks: NoteChunk[];
  versions: NoteVersion[];
  links: { title: string; target: number | null }[];
  backlinks: { id: number; title: string }[];
};

export type Suggestions = {
  similar: {
    a: { id: number; title: string };
    b: { id: number; title: string };
  }[];
  idle: { id: number; title: string }[];
};

export type NoteEdit = {
  title?: string;
  kind?: string;
  scope?: string;
  pinned?: boolean;
  body?: string;
};

function query(f: MemoryFilter): string {
  const p = new URLSearchParams();
  if (f.kind !== "all") p.set("kind", f.kind);
  if (f.by !== "all") p.set("by", f.by);
  if (f.show === "pinned") p.set("pinned", "true");
  if (f.show === "deleted") p.set("deleted", "true");
  if (f.q.trim()) p.set("q", f.q.trim());
  const s = p.toString();
  return s ? `?${s}` : "";
}

export const memoryApi = {
  list: (f: MemoryFilter = NO_MEMORY_FILTER) =>
    request<MemoryList>("GET", `/memory${query(f)}`),
  note: (id: number) => request<NoteDetail>("GET", `/memory/${id}`),
  create: (title: string, body: string) =>
    request<NoteSummary>("POST", "/memory", { title, body }),
  update: (id: number, edit: NoteEdit) =>
    request<NoteSummary>("PUT", `/memory/${id}`, edit),
  remove: (id: number) =>
    request<{ ok: boolean }>("POST", `/memory/${id}/delete`),
  restore: (id: number) =>
    request<{ ok: boolean }>("POST", `/memory/${id}/restore`),
  suggestions: () => request<Suggestions>("GET", "/memory/suggestions"),
  keepBoth: (a: number, b: number) =>
    request<{ ok: boolean }>("POST", "/memory/keep", { a, b }),
  merge: (keep: number, drop: number) =>
    request<NoteSummary>("POST", "/memory/merge", { keep, drop }),
};
