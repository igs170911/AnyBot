import type { PlanRow, Provider } from "../../../lib/api";

const DAYS = ["日", "一", "二", "三", "四", "五", "六"];

const hhmm = (d: Date) =>
  `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;

/** "09:00 重置" when it is today, otherwise "週一 09:00 重置". */
export function resetText(ms: number, now: Date = new Date()): string {
  const at = new Date(ms);
  const today = at.toDateString() === now.toDateString();
  return `${today ? "" : `週${DAYS[at.getDay()]} `}${hhmm(at)} 重置`;
}

/** When a row resets, in words: the exact time if known, else the agent's. */
export function rowReset(r: PlanRow, now: Date = new Date()): string {
  if (r.resets_at_ms !== null) return resetText(r.resets_at_ms, now);
  return r.reset_text ?? "";
}

/** Monday 00:00 of the week of `now`, local time, in milliseconds. */
export function weekStart(now: Date = new Date()): number {
  const back = (now.getDay() + 6) % 7;
  return new Date(
    now.getFullYear(),
    now.getMonth(),
    now.getDate() - back,
  ).getTime();
}

/** A whole percent, kept within 0 to 100. */
export function percentOf(used: number | null): number {
  return Math.min(100, Math.max(0, Math.round(used ?? 0)));
}

/** "已用 32% · 剩 68%". */
export function usedLeft(used: number): string {
  const u = percentOf(used);
  return `已用 ${u}% · 剩 ${100 - u}%`;
}

const STATE: Record<string, string> = {
  normal: "正常",
  warning: "快到上限",
  critical: "已達上限",
};

/** What a row says when it has no percentage. */
export function stateText(r: PlanRow): string {
  return STATE[r.severity ?? "normal"] ?? "正常";
}

/** "N 分鐘前更新" (hours past the first hour). */
export function agoText(atMs: number, nowMs: number = Date.now()): string {
  const min = Math.max(0, Math.floor((nowMs - atMs) / 60_000));
  if (min < 1) return "剛剛更新";
  if (min < 60) return `${min} 分鐘前更新`;
  return `${Math.floor(min / 60)} 小時前更新`;
}

/** The row used the most, among those with a percentage. */
export function highestRow(rows: PlanRow[]): PlanRow | null {
  let best: PlanRow | null = null;
  for (const r of rows) {
    if (r.used_percent !== null && r.used_percent > (best?.used_percent ?? -1))
      best = r;
  }
  return best;
}

/** The list row's text: "本週 18%" for the row used most, or null. */
export function planSummary(p: Provider): string | null {
  const r = highestRow(p.plan?.rows ?? []);
  return r ? `${r.label} ${percentOf(r.used_percent)}%` : null;
}

/** A number with thousands separators. */
export const num = (n: number) => n.toLocaleString("en-US");
