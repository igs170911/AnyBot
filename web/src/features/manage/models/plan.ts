import { t } from "../../../i18n";
import type { PlanRow, Provider } from "../../../lib/api";
import { codedText } from "../../../lib/codedText";

export { resetText, rowReset } from "../../../lib/planReset";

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
  return t("models.plan.usedLeft", { used: u, left: 100 - u });
}

const STATE = {
  normal: "models.plan.normal",
  warning: "models.plan.warning",
  critical: "models.plan.critical",
} as const;

/** What a row says when it has no percentage. */
export function stateText(r: PlanRow): string {
  const sev = r.severity as keyof typeof STATE | null;
  return t(STATE[sev ?? "normal"] ?? STATE.normal);
}

/** "N 分鐘前更新" (hours past the first hour). */
export function agoText(atMs: number, nowMs: number = Date.now()): string {
  const min = Math.max(0, Math.floor((nowMs - atMs) / 60_000));
  if (min < 1) return t("models.plan.justNow");
  if (min < 60) return t("models.plan.minAgo", { n: min });
  return t("models.plan.hourAgo", { n: Math.floor(min / 60) });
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
  return r ? `${codedText(r.label)} ${percentOf(r.used_percent)}%` : null;
}

/** A number with thousands separators. */
export const num = (n: number) => n.toLocaleString("en-US");
