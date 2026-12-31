/** Tasks, usage, files and work folders: the calls behind the 任務 and 檔案 pages. */
import { request } from "./request";

export type TaskStatus =
  | "running"
  | "waiting"
  | "done"
  | "failed"
  | "stopped"
  | "interrupted";

export type Task = {
  id: number;
  bot_id: number;
  thread_id: number;
  text: string;
  started_ms: number;
  last_ms: number;
  ended_ms: number | null;
  status: TaskStatus;
  /** Running with no event for a long time. */
  stuck: boolean;
  steps: number;
  reads: number;
  writes: number;
  runs: number;
  sends: number;
  failed: number;
  input: number;
  output: number;
  /** Null when the service has no price. */
  cost: number | null;
  model: string | null;
};

export type TaskStep = {
  seq: number;
  name: string;
  kind: "read" | "write" | "run" | "send" | null;
  target: string;
  outcome: string;
  duration_ms: number | null;
  excerpt: string;
};

export type TaskQuery = {
  bot?: number;
  status?: string;
  from?: number;
  to?: number;
  q?: string;
  after?: string | null;
};

export type DayUse = {
  /** Days since 1970-01-01 in the viewer's time zone. */
  day: number;
  bot_id: number;
  calls: number;
  input: number;
  output: number;
  cache_read?: number;
  cache_write?: number;
  cost: number;
  unpriced: boolean;
};
export type ToolUse = { bot_id: number; tool: string; n: number };
export type Usage = { days: DayUse[]; tools: ToolUse[] };
export type Price = {
  provider_id: number;
  name: string;
  price_in: number | null;
  price_out: number | null;
};

export type FileKind = "image" | "doc" | "sheet" | "code" | "media" | "other";
export type FileInfo = {
  id: string;
  name: string;
  bytes: number;
  mime: string;
  kind: FileKind;
  /** `out`: a Bot gave it to you; `in`: you gave it to a Bot. */
  dir: "out" | "in";
  bot_id: number;
  thread_id: number | null;
  machine: string;
  created_ms: number;
  sha12: string;
  viewed: boolean;
};
export type FileQuery = {
  kind?: string;
  bot?: number;
  thread?: number;
  from?: number;
  to?: number;
  q?: string;
  after?: number | null;
};
export type FileView = { device: string; at_ms: number };
export type DirEntry = {
  name: string;
  dir: boolean;
  bytes: number;
  mtime_ms: number;
};
/** What happened to one path of a delete: `code` says why not. */
export type DeleteResult = { path: string; ok: boolean; code?: string };
export type FilesUsage = {
  bytes: number;
  files: number;
  biggest: { name: string; bytes: number }[];
};

/** `?a=1&b=2` of the values that are set. */
export function queryString(
  q: Record<string, string | number | null | undefined>,
) {
  const p = new URLSearchParams();
  for (const [k, v] of Object.entries(q)) {
    if (v !== undefined && v !== null && v !== "") p.set(k, String(v));
  }
  const s = p.toString();
  return s ? `?${s}` : "";
}

export const activityApi = {
  tasks: (q: TaskQuery) =>
    request<{ tasks: Task[]; next: string | null }>(
      "GET",
      `/tasks${queryString({ ...q })}`,
    ),
  task: (id: number) =>
    request<{ task: Task; steps: TaskStep[]; truncated: boolean }>(
      "GET",
      `/tasks/${id}`,
    ),
  usage: (from: number, to: number, tz: number) =>
    request<Usage>("GET", `/usage${queryString({ from, to, tz })}`),
  prices: () =>
    request<{ prices: Price[] }>("GET", "/usage/prices").then((r) => r.prices),
  setPrice: (id: number, price_in: number | null, price_out: number | null) =>
    request<{ ok: boolean }>("PUT", `/usage/prices/${id}`, {
      price_in,
      price_out,
    }),
  files: (q: FileQuery) =>
    request<{ files: FileInfo[]; next: number | null }>(
      "GET",
      `/files${queryString({ ...q })}`,
    ),
  file: (id: string) =>
    request<{ file: FileInfo; views: FileView[] }>("GET", `/files/${id}`),
  filesUsage: () => request<FilesUsage>("GET", "/files/usage"),
  workdir: (bot: number, path: string, machine = "host") =>
    request<{ root: string; entries: DirEntry[] }>(
      "GET",
      `/workdir${queryString({ bot, path, machine })}`,
    ),
  workdirDelete: (bot: number, paths: string[], machine = "host") =>
    request<{ results: DeleteResult[] }>("POST", "/workdir/delete", {
      bot,
      machine,
      paths,
    }),
  workdirMkdir: (bot: number, path: string, name: string, machine = "host") =>
    request<{ ok: boolean; path: string; name: string }>(
      "POST",
      "/workdir/mkdir",
      { bot, machine, path, name },
    ),
  workdirRename: (bot: number, path: string, name: string, machine = "host") =>
    request<{ ok: boolean; path: string; from: string; name: string }>(
      "POST",
      "/workdir/rename",
      { bot, machine, path, name },
    ),
  workdirUpload: (bot: number, path: string, file: File, machine = "host") =>
    request<{ ok: boolean; path: string; name: string; bytes: number }>(
      "POST",
      `/workdir/upload${queryString({ bot, path, name: file.name, machine })}`,
      file,
    ),
};

/** Where the bytes of a file are. `view` counts as opened (the second tick). */
export function fileUrl(id: string, how: "thumb" | "view" | "download") {
  const flag =
    how === "view" ? "?view=1" : how === "download" ? "?download=1" : "";
  return `/api/files/${id}/content${flag}`;
}

/** A file of the Bot's work folder; `thread`: of the folder that conversation works in. */
export function workdirUrl(
  bot: number,
  path: string,
  download = false,
  thread?: number,
) {
  return `/api/workdir/file${queryString({ bot, thread, path, download: download ? 1 : undefined })}`;
}

/** Check whether a work-folder file exists and read its byte size (`null` when gone). */
export async function workdirHead(
  bot: number,
  path: string,
  thread?: number,
): Promise<{ ok: boolean; bytes: number | null }> {
  try {
    const r = await fetch(workdirUrl(bot, path, false, thread), {
      method: "HEAD",
      credentials: "same-origin",
    });
    return {
      ok: r.ok,
      bytes: r.ok ? Number(r.headers.get("content-length") ?? 0) : null,
    };
  } catch {
    return { ok: true, bytes: 0 };
  }
}
