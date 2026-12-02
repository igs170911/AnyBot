import type { PlanRow } from "./api";

const DAYS = ["日", "一", "二", "三", "四", "五", "六"];

const hhmm = (d: Date) =>
  `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;

/** "09:00" when it is today, otherwise "週一 09:00". */
export function resetClock(ms: number, now: Date = new Date()): string {
  const at = new Date(ms);
  const today = at.toDateString() === now.toDateString();
  return `${today ? "" : `週${DAYS[at.getDay()]} `}${hhmm(at)}`;
}

/** "09:00 重置" when it is today, otherwise "週一 09:00 重置". */
export function resetText(ms: number, now: Date = new Date()): string {
  return `${resetClock(ms, now)} 重置`;
}

/** When a row resets, in words: the exact time if known, else the agent's. */
export function rowReset(r: PlanRow, now: Date = new Date()): string {
  if (r.resets_at_ms !== null) return resetText(r.resets_at_ms, now);
  return r.reset_text ?? "";
}
