import { t } from "../../i18n";
import type { ChatThread } from "../../lib/api";

/** What the right side of a thread row shows. */
export type RowStatus =
  | { kind: "running" }
  | { kind: "queued" }
  | { kind: "waiting" }
  | { kind: "failed" }
  | { kind: "unread" }
  | { kind: "age"; label: string };

const MIN = 60_000;
const HOUR = 60 * MIN;
const DAY = 24 * HOUR;

/** A short "how long ago" for a thread's last activity. */
export function ageLabel(ms: number, now: number): string {
  const d = Math.max(0, now - ms);
  if (d < MIN) return t("threads.age.now");
  if (d < HOUR) return t("threads.age.min", { n: Math.floor(d / MIN) });
  if (d < DAY) return t("threads.age.hour", { n: Math.floor(d / HOUR) });
  if (d < 2 * DAY) return t("threads.age.yesterday");
  return t("threads.age.day", { n: Math.floor(d / DAY) });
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
  if (t.failed && !current) return { kind: "failed" };
  if (t.unread && !current) return { kind: "unread" };
  return { kind: "age", label: ageLabel(t.updated_ms, now) };
}

export const titleOf = (th: ChatThread) => th.title || t("threads.newThread");
