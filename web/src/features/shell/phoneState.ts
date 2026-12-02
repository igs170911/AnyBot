import { type Key, t } from "../../i18n";
import type { Bot } from "../../lib/api";

const WEEKDAY: Key[] = [
  "shell.wd.sun",
  "shell.wd.mon",
  "shell.wd.tue",
  "shell.wd.wed",
  "shell.wd.thu",
  "shell.wd.fri",
  "shell.wd.sat",
];
const MIN = 60_000;
const HOUR = 60 * MIN;
const DAY = 24 * HOUR;

/** The time at the right of a row: 剛剛, 3 分鐘, 1 小時, 昨天, 週一, then 月/日. */
export function ago(ms: number, now: number = Date.now()): string {
  const d = new Date(ms);
  const n = new Date(now);
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate());
  const days = Math.round((day(n).getTime() - day(d).getTime()) / DAY);
  const age = now - ms;
  if (age < MIN) return t("shell.ago.now");
  if (age < HOUR) return t("shell.ago.min", { n: Math.floor(age / MIN) });
  if (days === 0) return t("shell.ago.hour", { n: Math.floor(age / HOUR) });
  if (days === 1) return t("shell.ago.yesterday");
  if (days < 7) return t(WEEKDAY[d.getDay()] ?? "shell.wd.sun");
  return `${d.getMonth() + 1}/${d.getDate()}`;
}

/** Bots (and group chats) matching the words typed, by name, description or last line. */
export function filterRows(bots: Bot[], q: string): Bot[] {
  const needle = q.trim().toLowerCase();
  if (needle === "") return bots;
  return bots.filter(
    (b) =>
      b.name.toLowerCase().includes(needle) ||
      b.description.toLowerCase().includes(needle) ||
      (b.last_line ?? "").toLowerCase().includes(needle),
  );
}
