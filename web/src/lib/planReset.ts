import { getLang, t } from "../i18n";
import type { PlanRow } from "./api";
import { codedText } from "./codedText";

const weekday = (d: Date) =>
  new Intl.DateTimeFormat(getLang(), { weekday: "short" }).format(d);

const hhmm = (d: Date) =>
  `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;

/** "09:00" when it is today, otherwise "週一 09:00". */
export function resetClock(ms: number, now: Date = new Date()): string {
  const at = new Date(ms);
  const today = at.toDateString() === now.toDateString();
  return `${today ? "" : `${weekday(at)} `}${hhmm(at)}`;
}

/** "09:00 重置" when it is today, otherwise "週一 09:00 重置". */
export function resetText(ms: number, now: Date = new Date()): string {
  return t("lib.resetAt", { when: resetClock(ms, now) });
}

/** When a row resets, in words: the exact time if known, else the agent's. */
export function rowReset(r: PlanRow, now: Date = new Date()): string {
  if (r.resets_at_ms !== null) return resetText(r.resets_at_ms, now);
  return codedText(r.reset_text);
}
