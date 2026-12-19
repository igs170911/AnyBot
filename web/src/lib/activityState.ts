/** Logic of the 任務, 用量 and 檔案 pages that has no screen: grouping, ranges, numbers. */
import { t } from "../i18n";
import type { Status } from "../ui/StatusPill";
import type { DayUse, TaskStatus, TaskStep, ToolUse } from "./activityApi";

const DAY_MS = 86_400_000;

export function statusPill(s: TaskStatus): Status {
  switch (s) {
    case "running":
      return "running";
    case "waiting":
      return "wait";
    case "done":
      return "ok";
    case "failed":
    case "interrupted":
      return "error";
    case "stopped":
      return "untested";
  }
}

/** `1.5 MB`, `320 B`. */
export function humanBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  if (n < 1024 * 1024 * 1024) return `${(n / 1024 / 1024).toFixed(1)} MB`;
  return `${(n / 1024 / 1024 / 1024).toFixed(1)} GB`;
}

/** `950`, `12.3k`, `4.5M`. */
export function tokensText(n: number): string {
  if (n < 1000) return String(n);
  if (n < 1_000_000) return `${(n / 1000).toFixed(n < 10_000 ? 1 : 0)}k`;
  return `${(n / 1_000_000).toFixed(1)}M`;
}

/** `$0.0105`; cents are not enough for the small amounts one turn costs. */
export function usd(c: number): string {
  if (c === 0) return "$0";
  if (c < 0.1) return `$${c.toFixed(4)}`;
  return `$${c.toFixed(2)}`;
}

/** `45 s`, `3 m 20 s`, `1 h 5 m`, in the current language. */
export function durationText(ms: number): string {
  const s = Math.round(ms / 1000);
  if (s < 60) return t("tasks.dur.s", { n: s });
  const m = Math.floor(s / 60);
  if (m < 60) return t("tasks.dur.m", { m, s: s % 60 });
  return t("tasks.dur.h", { h: Math.floor(m / 60), m: m % 60 });
}

/** The viewer's midnight `days` ago and the end of today, in milliseconds. */
export function rangeOf(
  kind: "today" | "week" | "month",
  now: number,
): { from: number; to: number } {
  const midnight = new Date(now);
  midnight.setHours(0, 0, 0, 0);
  const back = kind === "today" ? 0 : kind === "week" ? 6 : 29;
  const from = midnight.getTime() - back * DAY_MS;
  // a day with a clock change is an hour off; a full extra day covers it
  return { from, to: midnight.getTime() + DAY_MS + DAY_MS / 2 };
}

/** Minutes east of UTC where the viewer is. */
export function tzMinutes(now: number): number {
  return -new Date(now).getTimezoneOffset();
}

/** `2026-12-02` of a day number from the server. */
export function dayLabel(day: number): string {
  return new Date(day * DAY_MS).toISOString().slice(0, 10);
}

export type DayGroup = {
  day: number;
  rows: DayUse[];
  input: number;
  output: number;
  cache_read: number;
  cache_write: number;
  cost: number;
  unpriced: boolean;
};

/** Total input tokens processed, including prompt-cache reads and writes. */
export function totalInput(u: {
  input: number;
  cache_read?: number;
  cache_write?: number;
}): number {
  return u.input + (u.cache_read ?? 0) + (u.cache_write ?? 0);
}

/** Share of total input tokens served from prompt cache (0–100), or null when no input. */
export function cacheHitRate(u: {
  input: number;
  cache_read?: number;
  cache_write?: number;
}): number | null {
  const total = totalInput(u);
  if (total <= 0) return null;
  const read = Math.max(0, u.cache_read ?? 0);
  return Math.min(100, Math.round((read / total) * 100));
}

/** Short label for one row's prompt-cache hit rate, e.g. `75% (6.0k)` or `—`. */
export function cacheHitText(u: {
  input: number;
  cache_read?: number;
  cache_write?: number;
}): string {
  const rate = cacheHitRate(u);
  if (rate === null) return t("tasks.usage.cacheNone");
  const read = u.cache_read ?? 0;
  return read > 0 ? `${rate}% (${tokensText(read)})` : `${rate}%`;
}

/** The usage rows by day, newest first, with each day's sum. */
export function groupDays(rows: DayUse[]): DayGroup[] {
  const by = new Map<number, DayGroup>();
  for (const r of rows) {
    const g = by.get(r.day) ?? {
      day: r.day,
      rows: [],
      input: 0,
      output: 0,
      cache_read: 0,
      cache_write: 0,
      cost: 0,
      unpriced: false,
    };
    g.rows.push(r);
    g.input += r.input;
    g.output += r.output;
    g.cache_read += r.cache_read ?? 0;
    g.cache_write += r.cache_write ?? 0;
    g.cost += r.cost;
    g.unpriced ||= r.unpriced;
    by.set(r.day, g);
  }
  return [...by.values()].sort((a, b) => b.day - a.day);
}

/** The tool counts of one Bot: tools by use, with clicks apart. */
export function toolsOf(tools: ToolUse[], bot: number): ToolUse[] {
  return tools.filter((x) => x.bot_id === bot).sort((a, b) => b.n - a.n);
}

export type DidGroups = Record<"read" | "write" | "run" | "send", TaskStep[]>;

/** What a task did, by kind; a path read twice is listed once. */
export function groupSteps(steps: TaskStep[]): DidGroups {
  const out: DidGroups = { read: [], write: [], run: [], send: [] };
  for (const s of steps) {
    if (!s.kind) continue;
    const list = out[s.kind];
    if (!list.some((x) => x.target === s.target && x.name === s.name)) {
      list.push(s);
    }
  }
  return out;
}

/** `14:05` today, `12/1 14:05` otherwise. */
export function whenText(ms: number, now: number): string {
  const d = new Date(ms);
  const hm = `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  const same = new Date(now).toDateString() === d.toDateString();
  return same ? hm : `${d.getMonth() + 1}/${d.getDate()} ${hm}`;
}

/** The sidebar number: tasks waiting for you plus tasks running. */
export function badgeCount(c: { waiting: number; running: number }): number {
  return c.waiting + c.running;
}
