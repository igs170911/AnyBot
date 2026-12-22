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
  /** Always wanted (pinned or for all Bots), but there is no room for it every turn; only in the list. */
  left_out?: boolean;
};

export type MemoryStats = {
  notes: number;
  chunks: number;
  pinned: number;
  deleted: number;
  pinned_tokens: number;
  pinned_budget: number;
  /** How far search by meaning is (FR-mem-10). */
  meaning?: MeaningState;
};

/** Which model makes the vectors of search by meaning (FR-mem-10). */
export type EmbedSource = "builtin" | "ollama" | "openai";

export type EmbedChoice = {
  source: EmbedSource;
  /** The saved model service of a remote source; 0 for none. */
  provider: number;
  model: string;
};

export type EmbedState = EmbedChoice & {
  meaning: MeaningState;
  /** The name of the model in use. */
  using: string;
  /** Which model made the stored vectors, and how many. */
  vectors: { model: string; count: number }[];
};

/** What the test of a model found: its vector size and one call's time, or why not. */
export type EmbedTest =
  | { ok: true; dim: number; ms: number }
  | { ok: false; kind: string; error: string };

export type MeaningState = {
  state: "waiting" | "fetching" | "indexing" | "ready" | "failed";
  done?: number;
  total?: number;
};

/** One chunk the test bench found, with the score of each step (FR-mem-33). */
export type ProbeRow = {
  note_id: number;
  chunk_id: number;
  title: string;
  heading: string;
  text: string;
  text_rank: number | null;
  coverage: number;
  vec_rank: number | null;
  similarity: number;
  fused: number;
  via: string | null;
  pinned: boolean;
  recent: boolean;
  stale: boolean;
  score: number;
  place: number;
  /** Among the chunks a message would bring. */
  brought: boolean;
};

/** A point of the memory map (FR-mem-35). */
export type MapNode = {
  id: number;
  title: string;
  kind: NoteKind;
  scope: NoteScope;
  owner_bot: number | null;
  chunks: number;
  uses: number;
  created_ms: number;
  updated_ms: number;
};

/** The memory map: points, `[[links]]` and pairs alike in meaning `[a, b, score]` (FR-mem-36). */
export type MapData = {
  nodes: MapNode[];
  links: [number, number][];
  similar: [number, number, number][];
  meaning: MeaningState;
};

export type ProbeResult = {
  meaning: MeaningState;
  min_score: number;
  rows: ProbeRow[];
};

export type MemoryFilter = {
  kind: string;
  by: string;
  /** "all" | "pinned" | "deleted" */
  show: string;
  q: string;
};

export const NO_MEMORY_FILTER: MemoryFilter = {
  kind: "all",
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
  /** `revision` counts the versions of the text: it goes up when the text changes. */
  note: NoteSummary & { body: string; revision: number };
  chunks: NoteChunk[];
  versions: NoteVersion[];
  links: { title: string; target: number | null }[];
  backlinks: { id: number; title: string }[];
  /** The notes nearest in meaning (FR-mem-32). */
  similar?: { id: number; title: string; kind: NoteKind; score: number }[];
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
  /** The `revision` this edit started from: 409 when the text has changed since. */
  expected_revision?: number;
};

/** Which notes the page shows: one Bot's own, or the shared ones (「關於你」). */
export type MemorySide = { side: "own"; bot: number } | { side: "shared" };

function sideParams(p: URLSearchParams, where: MemorySide) {
  if (where.side === "own") {
    p.set("scope", "bot");
    p.set("bot", String(where.bot));
  } else p.set("scope", "all");
}

function query(f: MemoryFilter, where: MemorySide): string {
  const p = new URLSearchParams();
  sideParams(p, where);
  if (f.kind !== "all") p.set("kind", f.kind);
  if (f.by !== "all") p.set("by", f.by);
  if (f.show === "pinned") p.set("pinned", "true");
  if (f.show === "deleted") p.set("deleted", "true");
  if (f.q.trim()) p.set("q", f.q.trim());
  const s = p.toString();
  return s ? `?${s}` : "";
}

export const memoryApi = {
  list: (where: MemorySide, f: MemoryFilter = NO_MEMORY_FILTER) =>
    request<MemoryList>("GET", `/memory${query(f, where)}`),
  note: (id: number) => request<NoteDetail>("GET", `/memory/${id}`),
  /** A new note: of `bot` when given, else shared with every Bot. */
  create: (
    title: string,
    body: string,
    bot?: number,
    source?: { source_thread_id: number; source_event_seq: number },
  ) => request<NoteSummary>("POST", "/memory", { title, body, bot, ...source }),
  update: (id: number, edit: NoteEdit) =>
    request<NoteSummary>("PUT", `/memory/${id}`, edit),
  remove: (id: number) =>
    request<{ ok: boolean }>("POST", `/memory/${id}/delete`),
  restore: (id: number) =>
    request<{ ok: boolean }>("POST", `/memory/${id}/restore`),
  suggestions: (where: MemorySide) => {
    const p = new URLSearchParams();
    sideParams(p, where);
    return request<Suggestions>("GET", `/memory/suggestions?${p}`);
  },
  keepBoth: (a: number, b: number) =>
    request<{ ok: boolean }>("POST", "/memory/keep", { a, b }),
  /** Notes that match `q` (words and meaning), as `bot` sees them (every note without). */
  search: (q: string, bot?: number) => {
    const p = new URLSearchParams({ q, scope: "any" });
    if (bot !== undefined) p.set("bot", String(bot));
    return request<MemoryList>("GET", `/memory?${p}`);
  },
  /** The memory map, as `bot` sees it (every note without). */
  map: (bot?: number) =>
    request<MapData>(
      "GET",
      `/memory/map${bot === undefined ? "" : `?bot=${bot}`}`,
    ),
  /** The search test bench: what `q` finds, step by step. */
  probe: (q: string, bot?: number) =>
    request<ProbeResult>("POST", "/memory/probe", { q, bot }),
  embedder: () => request<EmbedState>("GET", "/memory/embedder"),
  setEmbedder: (c: EmbedChoice) =>
    request<EmbedState>("PUT", "/memory/embedder", c),
  testEmbedder: (c: EmbedChoice) =>
    request<EmbedTest>("POST", "/memory/embedder/test", c),
  merge: (keep: number, drop: number) =>
    request<NoteSummary>("POST", "/memory/merge", { keep, drop }),
};
