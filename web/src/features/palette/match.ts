/** Case-insensitive substring matching for the ⌘K palette: lower score ranks first. */

/** `0` for a prefix, `1 + index` for a substring, `null` for no match. An empty query matches everything at 0. */
export function score(query: string, text: string): number | null {
  const q = query.trim().toLowerCase();
  if (q === "") return 0;
  const at = text.toLowerCase().indexOf(q);
  if (at < 0) return null;
  return at === 0 ? 0 : 1 + at;
}

/** The items that match, best first; ties keep their original order. */
export function rank<T>(
  query: string,
  items: T[],
  text: (t: T) => string,
): T[] {
  return items
    .map((item, i) => ({ item, i, s: score(query, text(item)) }))
    .filter((x): x is { item: T; i: number; s: number } => x.s !== null)
    .sort((a, b) => a.s - b.s || a.i - b.i)
    .map((x) => x.item);
}

/** Move a highlight by `by`, wrapping around a list of `n` rows. */
export function step(at: number, by: number, n: number): number {
  if (n <= 0) return 0;
  return (((at + by) % n) + n) % n;
}

const WEEK = ["日", "一", "二", "三", "四", "五", "六"];

/** `今天`, `昨天`, `週一` (within the last week), else `11月2日`. */
export function whenLabel(ms: number, now: number = Date.now()): string {
  const d = new Date(ms);
  const n = new Date(now);
  const day = (x: Date) =>
    new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const days = Math.round((day(n) - day(d)) / 86_400_000);
  if (days <= 0) return "今天";
  if (days === 1) return "昨天";
  if (days < 7) return `週${WEEK[d.getDay()]}`;
  return `${d.getMonth() + 1}月${d.getDate()}日`;
}
