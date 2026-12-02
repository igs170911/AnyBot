import type { PlanLimit, Provider } from "../../../lib/api";

/** The limits shown, in order, with their names. */
export const PLAN_ROWS: [kind: string, label: string][] = [
  ["five_hour", "5 小時"],
  ["seven_day", "本週"],
  ["seven_day_opus", "本週 Opus"],
  ["seven_day_sonnet", "本週 Sonnet"],
];

const DAYS = ["日", "一", "二", "三", "四", "五", "六"];

const hhmm = (d: Date) =>
  `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;

/** "09:00 重置" when it is today, otherwise "週一 09:00 重置". */
export function resetText(ms: number, now: Date = new Date()): string {
  const at = new Date(ms);
  const today = at.toDateString() === now.toDateString();
  return `${today ? "" : `週${DAYS[at.getDay()]} `}${hhmm(at)} 重置`;
}

/** A whole percent, kept within 0 to 100. */
export function percentOf(l: PlanLimit): number {
  return Math.min(100, Math.max(0, Math.round(l.percent ?? 0)));
}

/** The short text of the list row: "5 小時 32%", or null when unknown. */
export function planSummary(p: Provider): string | null {
  const l = p.plan?.five_hour;
  if (p.agent_kind !== "claude" || !l || l.percent === null) return null;
  return `5 小時 ${percentOf(l)}%`;
}
