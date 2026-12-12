import { t } from "../../i18n";
import type { ChatThread } from "../../lib/api";

export type ThreadGroupKey = "today" | "yesterday" | "week" | "older";

export type ThreadGroup = {
  key: ThreadGroupKey;
  label: string;
  items: { thread: ChatThread; index: number }[];
};

const DAY_MS = 24 * 60 * 60 * 1000;

function bucketOf(ms: number, startOfToday: number): ThreadGroupKey {
  if (ms >= startOfToday) return "today";
  if (ms >= startOfToday - DAY_MS) return "yesterday";
  if (ms >= startOfToday - 7 * DAY_MS) return "week";
  return "older";
}

/** Group threads by recency while preserving each item's flat index for keyboard navigation. */
export function groupThreads(
  threads: ChatThread[],
  now = Date.now(),
): ThreadGroup[] {
  const d = new Date(now);
  const startOfToday = new Date(
    d.getFullYear(),
    d.getMonth(),
    d.getDate(),
  ).getTime();

  const buckets: Record<
    ThreadGroupKey,
    { thread: ChatThread; index: number }[]
  > = {
    today: [],
    yesterday: [],
    week: [],
    older: [],
  };

  threads.forEach((thread, index) => {
    buckets[bucketOf(thread.updated_ms, startOfToday)].push({ thread, index });
  });

  const order: { key: ThreadGroupKey; label: string }[] = [
    { key: "today", label: t("threads.groups.today") },
    { key: "yesterday", label: t("threads.groups.yesterday") },
    { key: "week", label: t("threads.groups.week") },
    { key: "older", label: t("threads.groups.older") },
  ];

  return order
    .filter((o) => buckets[o.key].length > 0)
    .map((o) => ({ key: o.key, label: o.label, items: buckets[o.key] }));
}
