import { DAYS, type Day } from "../../lib/api/schedule";

/** Local midnight of the day `ms` falls on. */
export function dayStart(ms: number): number {
  const d = new Date(ms);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}

/** `n` calendar days after `ms` (summer time kept right). */
export function addDays(ms: number, n: number): number {
  const d = new Date(ms);
  d.setDate(d.getDate() + n);
  return d.getTime();
}

/** The Monday that starts the week of `ms`; weeks start on Monday. */
export function weekStart(ms: number): number {
  const d = new Date(dayStart(ms));
  return addDays(d.getTime(), -((d.getDay() + 6) % 7));
}

/** The weekday of `ms`. */
export function dayOf(ms: number): Day {
  return DAYS[(new Date(ms).getDay() + 6) % 7];
}

export type View = "day" | "week" | "month";

/** The days a view shows around `at`: [from, to) and how many days. */
export function span(view: View, at: number): { from: number; days: number } {
  if (view === "day") return { from: dayStart(at), days: 1 };
  if (view === "week") return { from: weekStart(at), days: 7 };
  const first = new Date(dayStart(at));
  first.setDate(1);
  return { from: weekStart(first.getTime()), days: 42 };
}

/** Where 「‹」 or 「›」 moves `at` to. */
export function step(view: View, at: number, dir: -1 | 1): number {
  if (view === "day") return addDays(at, dir);
  if (view === "week") return addDays(at, 7 * dir);
  const d = new Date(dayStart(at));
  d.setDate(1);
  d.setMonth(d.getMonth() + dir);
  return d.getTime();
}

export const pad = (n: number) => String(n).padStart(2, "0");

/** `HH:MM` of `ms`. */
export function clock(ms: number): string {
  const d = new Date(ms);
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** `YYYY-MM-DD` of `ms`. */
export function isoDay(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}
