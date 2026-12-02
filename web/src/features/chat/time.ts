/** Messages further apart than this get a time line between them. */
export const STAMP_GAP_MS = 30 * 60_000;

const WEEK = ["日", "一", "二", "三", "四", "五", "六"];

/** `上午9:50` / `下午6:05` (12 hour clock, like the old app). */
export function clock(ms: number): string {
  const d = new Date(ms);
  const h = d.getHours();
  const h12 = h % 12 === 0 ? 12 : h % 12;
  return `${h < 12 ? "上午" : "下午"}${h12}:${String(d.getMinutes()).padStart(2, "0")}`;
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
  const day = `${d.getMonth() + 1}月${d.getDate()}日`;
  if (d.getFullYear() === n.getFullYear())
    return `${day}週${WEEK[d.getDay()]} ${clock(ms)}`;
  return `${d.getFullYear()}年${day} ${clock(ms)}`;
}

/** Whether a time line goes between a message at `before` and the next one at `at`. */
export function needsStamp(before: number | null, at: number): boolean {
  if (before === null) return true;
  if (at - before > STAMP_GAP_MS) return true;
  return !sameDay(new Date(before), new Date(at));
}
