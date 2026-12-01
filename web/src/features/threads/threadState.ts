import type { ChatThread } from "../../lib/api";

/** What the right side of a thread row shows. */
export type RowStatus =
  | { kind: "running" }
  | { kind: "queued" }
  | { kind: "waiting" }
  | { kind: "unread" }
  | { kind: "age"; label: string };

const MIN = 60_000;
const HOUR = 60 * MIN;
const DAY = 24 * HOUR;

/** A short "how long ago" for a thread's last activity. */
export function ageLabel(ms: number, now: number): string {
  const d = Math.max(0, now - ms);
  if (d < MIN) return "剛剛";
  if (d < HOUR) return `${Math.floor(d / MIN)} 分鐘前`;
  if (d < DAY) return `${Math.floor(d / HOUR)} 小時前`;
  if (d < 2 * DAY) return "昨天";
  return `${Math.floor(d / DAY)} 天前`;
}

/** Busy states win over unread; the thread being read is never unread. */
export function statusOf(
  t: ChatThread,
  current: boolean,
  now: number,
): RowStatus {
  if (t.state === "running") return { kind: "running" };
  if (t.state === "queued") return { kind: "queued" };
  if (t.state === "waiting") return { kind: "waiting" };
  if (t.unread && !current) return { kind: "unread" };
  return { kind: "age", label: ageLabel(t.updated_ms, now) };
}

export const titleOf = (t: ChatThread) => t.title || "新對話";
