/** Body patterns: recolour cells of the body, keeping its shading. */

export const PATTERN_LABEL: Record<string, string> = {
  none: "素色",
  stripes: "條紋",
  camo: "迷彩",
  check: "格紋",
  gradient: "漸層",
  holo: "全息",
  drip: "滴漆",
  sticker: "貼紙",
};

/** Patterns that use a second colour, with its default. */
export const PATTERN_COLOR: Record<string, string> = {
  stripes: "#ffffff",
  gradient: "#ff2fb9",
  drip: "#f5c542",
  check: "#1d1a17",
  camo: "#3d4a2a",
};

function channels(c: string): number[] {
  return [1, 3, 5].map((i) => Number.parseInt(c.slice(i, i + 2), 16));
}

export function mix(a: string, b: string, t: number): string {
  const p = channels(a);
  const q = channels(b);
  const v = p.map((x, i) =>
    Math.round(x + ((q[i] ?? 0) - x) * t)
      .toString(16)
      .padStart(2, "0"),
  );
  return `#${v.join("")}`;
}

const HOLO = ["#ff9de2", "#9de7ff", "#c9ff9d", "#fff19d", "#d6a8ff"];
const STICKER = ["#ff2fb9", "#00e5ff", "#fff200"];
const DRIP = [0, 2, 1, 3, 0, 2, 3, 1, 0, 2, 1, 3, 0, 2, 3, 1];

export type PatternCtx = {
  /** Cell in body coordinates (0..15). */
  x: number;
  y: number;
  /** Top and bottom body rows, in body coordinates. */
  top: number;
  bottom: number;
  /** The cell's current colour and the face's base colour. */
  fill: string;
  base: string;
  color?: string;
};

/** The colour a body cell gets under a pattern. */
export function patternFill(kind: string, c: PatternCtx): string {
  const { x, y, fill, color } = c;
  switch (kind) {
    case "stripes":
      return (y - c.top) % 3 === 0 ? mix(fill, color ?? "#ffffff", 0.75) : fill;
    case "camo": {
      const n = (x * 7 + y * 13 + ((x * y) % 5)) % 9;
      if (n < 3) return mix(fill, color ?? "#3d4a2a", 0.6);
      return n < 5 ? mix(fill, "#8a7a4a", 0.5) : fill;
    }
    case "gradient": {
      const t = (y - c.top) / Math.max(1, c.bottom - c.top);
      return mix(c.base, color ?? "#ff2fb9", t);
    }
    case "holo":
      return mix(fill, HOLO[(x + y) % HOLO.length] ?? fill, 0.55);
    case "drip": {
      const d = DRIP[x] ?? 0;
      return y >= c.bottom - 3 && y >= c.bottom - d
        ? (color ?? "#ff2fb9")
        : fill;
    }
    case "check":
      return (Math.floor(x / 2) + Math.floor(y / 2)) % 2 === 0
        ? mix(fill, color ?? "#1d1a17", 0.3)
        : fill;
    case "sticker":
      return (x * 5 + y * 3) % 11 === 0 ? (STICKER[(x + y) % 3] ?? fill) : fill;
    default:
      return fill;
  }
}
