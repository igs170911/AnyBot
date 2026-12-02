import { type Key, t } from "../../i18n";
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

const WEEK: Key[] = [
  "palette.wd.sun",
  "palette.wd.mon",
  "palette.wd.tue",
  "palette.wd.wed",
  "palette.wd.thu",
  "palette.wd.fri",
  "palette.wd.sat",
];

/** Today, Yesterday, a weekday (within the last week), else the date. */
export function whenLabel(ms: number, now: number = Date.now()): string {
  const d = new Date(ms);
  const n = new Date(now);
  const day = (x: Date) =>
    new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const days = Math.round((day(n) - day(d)) / 86_400_000);
  if (days <= 0) return t("palette.when.today");
  if (days === 1) return t("palette.when.yesterday");
  if (days < 7)
    return t("palette.when.weekday", {
      d: t(WEEK[d.getDay()] ?? "palette.wd.sun"),
    });
  return t("palette.when.date", {
    m: d.getMonth() + 1,
    d: d.getDate(),
    mon: d.toLocaleString("en-US", { month: "short" }),
  });
}
