import type { Bot } from "../../lib/api";

const MIN = 60_000;
const HOUR = 60 * MIN;
const DAY = 24 * HOUR;
const WEEKDAY = ["週日", "週一", "週二", "週三", "週四", "週五", "週六"];

/** The time at the right of a row: 剛剛, 3 分鐘, 1 小時, 昨天, 週一, then 月/日. */
export function ago(ms: number, now: number = Date.now()): string {
  const d = new Date(ms);
  const n = new Date(now);
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate());
  const days = Math.round((day(n).getTime() - day(d).getTime()) / DAY);
  const age = now - ms;
  if (age < MIN) return "剛剛";
  if (age < HOUR) return `${Math.floor(age / MIN)} 分鐘`;
  if (days === 0) return `${Math.floor(age / HOUR)} 小時`;
  if (days === 1) return "昨天";
  if (days < 7) return WEEKDAY[d.getDay()] ?? "";
  return `${d.getMonth() + 1}/${d.getDate()}`;
}

/** Bots (and group chats) matching the words typed, by name or last line. */
export function filterRows(bots: Bot[], q: string): Bot[] {
  const needle = q.trim().toLowerCase();
  if (needle === "") return bots;
  return bots.filter(
    (b) =>
      b.name.toLowerCase().includes(needle) ||
      (b.last_line ?? "").toLowerCase().includes(needle),
  );
}
