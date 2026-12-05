import { dayStart } from "../../lib/scheduleRule";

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

export { clock, dayOf, dayStart, isoDay, pad } from "../../lib/scheduleRule";
