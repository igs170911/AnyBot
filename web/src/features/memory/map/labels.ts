/** A name that wants to be on the map: middle-top at (`x`, `y`) on screen. */
export type Wish = {
  text: string;
  x: number;
  y: number;
  /** Widest it may be; longer is cut with 「…」. */
  max: number;
  /** A group's name: bolder, and measured so. */
  big?: boolean;
  /** Shown even over another name (the note that is open). */
  must?: boolean;
  /** Greyed: not what is being looked at. */
  faint?: boolean;
};
export type Label = Wish & { w: number };

/** Height of a line of small and of big text, with a little air. */
const LINE = 16;
const BIG = 20;
const AIR = 4;

/** `text` cut to `max` wide. */
export function cut(
  text: string,
  max: number,
  measure: (s: string) => number,
): string {
  if (measure(text) <= max) return text;
  const chars = [...text];
  let [lo, hi] = [0, chars.length];
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (measure(`${chars.slice(0, mid).join("")}…`) <= max) lo = mid;
    else hi = mid - 1;
  }
  return `${chars.slice(0, lo).join("")}…`;
}

/**
 * The names that fit, most wanted first (`wishes` is in that order): one that
 * would touch a name already there is left out until the map is closer.
 */
export function pickLabels(
  wishes: Wish[],
  measure: (s: string, big: boolean) => number,
): Label[] {
  const out: Label[] = [];
  for (const wish of wishes) {
    const big = wish.big ?? false;
    const text = cut(wish.text, wish.max, (s) => measure(s, big));
    const w = measure(text, big);
    const free = out.every(
      (o) =>
        Math.abs(o.x - wish.x) >= (o.w + w) / 2 + AIR ||
        wish.y >= o.y + (o.big ? BIG : LINE) ||
        o.y >= wish.y + (big ? BIG : LINE),
    );
    if (free || wish.must) out.push({ ...wish, text, w });
  }
  return out;
}
