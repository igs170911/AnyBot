import { t } from "../../i18n";

/** Messages further apart than this get a time line between them. */
export const STAMP_GAP_MS = 30 * 60_000;

/** `上午9:50` / `下午6:05` (12 hour clock, like the old app). */
export function clock(ms: number): string {
  const d = new Date(ms);
  const h = d.getHours();
  const h12 = h % 12 === 0 ? 12 : h % 12;
  return t(h < 12 ? "chat.time.am" : "chat.time.pm", {
    h: h12,
    m: String(d.getMinutes()).padStart(2, "0"),
  });
}

function sameDay(a: Date, b: Date): boolean {
  return (
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate()
  );
}

/**
 * The grey line between messages: today `上午9:50`, this year
 * `11月2日週一 上午9:50`, older `2025年11月2日 上午9:50`.
 */
export function dateLabel(ms: number, now: number = Date.now()): string {
  const d = new Date(ms);
  const n = new Date(now);
  if (sameDay(d, n)) return clock(ms);
  const day = t("chat.time.day", {
    mon: t("chat.time.months").split(",")[d.getMonth()] ?? "",
    d: d.getDate(),
  });
  if (d.getFullYear() === n.getFullYear())
    return t("chat.time.thisYear", {
      day,
      wd: t("chat.time.weekdays").split(",")[d.getDay()] ?? "",
      clock: clock(ms),
    });
  return t("chat.time.older", { y: d.getFullYear(), day, clock: clock(ms) });
}

/** Whether a time line goes between a message at `before` and the next one at `at`. */
export function needsStamp(before: number | null, at: number): boolean {
  if (before === null) return true;
  if (at - before > STAMP_GAP_MS) return true;
  return !sameDay(new Date(before), new Date(at));
}
